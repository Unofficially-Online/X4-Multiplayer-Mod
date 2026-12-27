"""Interior nav helpers at the gate's join (determinism/navigation/nav_mesh.h, native_gate_nav_mesh, stop reason 186, default off):
probe arming, the receipt in the declared state ('sync' only), NAV_MESH_ROW drains, status and stop rows, refusals, the
option checker and the registry. The native half (the stubs, the join, the TLS time, the busy deferral, the image facts)
is tested in C: src/native/engine/determinism/navigation/tests/test_nav_mesh.h."""
from pathlib import Path
import re
import sys
import unittest
from native_text import code, module, x4_values  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(ROOT/'tools/dev'))
import test_native_gate_probe as probe  # noqa: E402
import check_gate_options as options  # noqa: E402

HEADER = module(ROOT/'src/native/engine/determinism/navigation/nav_mesh.h')   # the umbrella with its parts
REGISTRY = (ROOT/'docs/LOCKSTEP-REGISTRY.txt').read_text(encoding='utf-8')
PROBE = (ROOT/'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')

MOCKS = '''
  local gate=package.loadlib('gate')();order={};frames=0
  gate.nav_mesh=function(mode,model,pose,release) order[#order+1]='mesh:'..tostring(mode)..(model and ':'..model or '')..(pose and '/'..pose or '')..
    (release and '+'..release or '');return mesh_native or 1 end
  gate.nav_mesh_report=function() return nil end
  gate.nav_mesh_agree=function() return 'NMA_1' end
  gate.nav_mesh_watch=function() order[#order+1]='watch';return watch_native or 1 end
  req_rows={[0]='index=0 tick=8631 thread=1 scope=0 key=00000000000a214c klass=0 box=1.000,2.000,3.000,4.000 site=116e7e6 listener=2c7a628'}
  geom_rows={[0]='index=0 take=8631 kind=regenerate key=00000000000a214c klass=0 i=0/31 gkind=1 owner=00000000000a2152 src=bank'}
  gate.nav_mesh_req_row=function(i) local row=req_rows[i];req_rows[i]=nil;return row end
  gate.nav_mesh_geom_row=function(i) local row=geom_rows[i];geom_rows[i]=nil;return row end
  gate.nav_mesh_window=function(t) order[#order+1]='window:'..tostring(t);return 1 end
  gate.nav_mesh_status=function() return 'mode=sync installed=1 stage=armed' end
  mesh_rows={[0]='index=0 tick=1 kind=generate key=000000000001b5af klass=0 joined=1 time=4030000000000000 us=1200',
             [1]='index=1 tick=1 kind=regenerate key=000000000001b5af klass=0 joined=1 time=4030000000000000 us=300'}
  gate.nav_mesh_row=function(i) local row=mesh_rows[i];mesh_rows[i]=nil;return row end
  gate.nav_mesh_frame=function() frames=frames+1;return 'NMESH_1:2:00000000deadbeef' end
  X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
'''


class NavMeshProbeTests(unittest.TestCase):
    setUp = probe.SnapshotProbeTests.setUp

    def run_session(self, mode):
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh='%s'" % mode + MOCKS)
        self.lua.execute(probe.SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads, 1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(probe.SOURCE);self.lua.execute('update();state.issued=2;update()')
        return list(self.lua.globals().logs.values())

    def test_sync_arms_and_joins_the_receipt_to_the_declared_state(self):
        lines = self.run_session('sync')
        self.assertEqual(list(self.lua.globals().order.values()), ['mesh:sync', 'mesh:sync'])   # again after the UI reload
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=sync') for line in lines))
        self.assertIn('|NMESH_1:2:00000000deadbeef', self.lua.globals().hashed_data)
        self.assertEqual(self.lua.globals().frames, 2)                       # every admitted tick
        self.assertEqual(sum('NAV_MESH_ROW index=0 tick=1 kind=generate' in line for line in lines), 1)
        self.assertEqual(sum('NAV_MESH_ROW index=1 tick=1 kind=regenerate' in line for line in lines), 1)
        self.assertTrue(any('NAV_MESH tick=1 mode=sync installed=1' in line for line in lines))
        self.lua.execute("state.active=0;state.completed=2;setmetatable(state,{__index=function() return 0 end})");self.lua.execute('update()')
        lines = list(self.lua.globals().logs.values())
        self.assertTrue(any('NAV_MESH_STOP mode=sync installed=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_async_arms_with_its_model_and_joins_the_receipt_to_the_declared_state(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh_model='5000:100:20000:200:2:1800:0:1'")
        lines = self.run_session('async')
        self.assertEqual(list(self.lua.globals().order.values()),
                         ['mesh:async:5000:100:20000:200:2:1800:0:1', 'mesh:async:5000:100:20000:200:2:1800:0:1'])
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=async model=5000:100:20000:200:2:1800:0:1') for line in lines))
        self.assertIn('|NMESH_1:2:00000000deadbeef', self.lua.globals().hashed_data)   # the mock's receipt text
        self.assertEqual(self.lua.globals().frames, 2)

    def test_async_without_a_model_uses_the_built_in_one(self):
        lines = self.run_session('async')
        self.assertEqual(list(self.lua.globals().order.values()), ['mesh:async', 'mesh:async'])
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=async') for line in lines))

    def test_async_takes_the_pose_rule(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh_pose='sim'")
        lines = self.run_session('async')
        self.assertEqual(list(self.lua.globals().order.values()), ['mesh:async/sim', 'mesh:async/sim'])
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=async pose=sim') for line in lines))

    def test_async_takes_the_model_release_rule(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh_release='model'")
        lines = self.run_session('async')
        self.assertEqual(list(self.lua.globals().order.values()), ['mesh:async+model', 'mesh:async+model'])
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=async release=model') for line in lines))
        self.assertFalse(any('INPUT_SECTION ARMED section=navmesh' in line for line in lines))   # 'model': no section

    def test_the_watch_arms_after_the_mesh_and_drains_its_rows(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh_watch=true")
        lines = self.run_session('async')
        self.assertEqual(list(self.lua.globals().order.values()), ['mesh:async', 'watch', 'mesh:async', 'watch'])
        self.assertTrue(any(line.endswith('NAV_MESH_WATCH_ARMED') for line in lines))
        self.assertEqual(sum('NAV_MESH_REQ_ROW index=0 tick=8631 ' in line for line in lines), 1)
        self.assertEqual(sum('NAV_MESH_GEOM_ROW index=0 take=8631 ' in line for line in lines), 1)

    def test_observe_logs_rows_and_leaves_the_declared_state_alone(self):
        lines = self.run_session('observe')
        self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=observe') for line in lines))
        self.assertNotIn('NMESH_1', self.lua.globals().hashed_data)
        self.assertEqual(self.lua.globals().frames, 0)
        self.assertEqual(sum('NAV_MESH_ROW index=0 ' in line for line in lines), 1)

    def test_refusals(self):
        for config in ("X4LAN_CONFIG.native_gate_nav_mesh='deadline'", "X4LAN_CONFIG.native_gate_nav_mesh=true",
                       "X4LAN_CONFIG.native_gate_nav_mesh='sync';mesh_native=0",
                       "X4LAN_CONFIG.native_gate_nav_mesh='sync';X4LAN_CONFIG.native_gate_nav_mesh_model='5000:100:20000:200:2:1800:0:1'",
                       "X4LAN_CONFIG.native_gate_nav_mesh='async';X4LAN_CONFIG.native_gate_nav_mesh_model=5",
                       "X4LAN_CONFIG.native_gate_nav_mesh='observe';X4LAN_CONFIG.native_gate_nav_mesh_pose='sim'",
                       "X4LAN_CONFIG.native_gate_nav_mesh='async';X4LAN_CONFIG.native_gate_nav_mesh_pose='live'",
                       "X4LAN_CONFIG.native_gate_nav_mesh='async';X4LAN_CONFIG.native_gate_nav_mesh_watch=true;watch_native=0",
                       # only 'async' waits for releases
                       "X4LAN_CONFIG.native_gate_nav_mesh='sync';X4LAN_CONFIG.native_gate_nav_mesh_release='agreed'",
                       "X4LAN_CONFIG.native_gate_nav_mesh='async';X4LAN_CONFIG.native_gate_nav_mesh_release='soon'"):
            with self.subTest(config=config):
                self.setUp()
                self.lua.execute(config+MOCKS)
                self.lua.execute(probe.SOURCE);self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().loads, 0)
                self.assertTrue(any('nav mesh refused' in line for line in self.lua.globals().logs.values()), config)
        # 'agreed' rides the protocol 3 input wire: without it (this session has none) the probe does not load.
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_nav_mesh='async';X4LAN_CONFIG.native_gate_nav_mesh_release='agreed'"+MOCKS)
        with self.assertRaisesRegex(Exception, 'navmesh inputs need the protocol 3 input wire'):
            self.lua.execute(probe.SOURCE)


class NavMeshOptionTests(unittest.TestCase):
    BASE = 'X4LAN_CONFIG.native_gate_snapshot_sha = "%s"\n' % ('a'*64)   # a snapshot boot, as every probe-armed option needs

    def failures(self, text):
        return [f['rule'] for f in options.check(text)[1] if 'nav_mesh' in f['rule']]

    def test_modes_need_the_world_identities(self):
        ids = 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        for value in ("'observe'", '"sync"', "'async'"):
            with self.subTest(value=value):
                self.assertEqual(self.failures(self.BASE+ids+'X4LAN_CONFIG.native_gate_nav_mesh = %s\n' % value), [])
        self.assertEqual(len(self.failures(self.BASE+"X4LAN_CONFIG.native_gate_nav_mesh = 'sync'\n")), 1)
        self.assertEqual(len(self.failures(self.BASE+ids+"X4LAN_CONFIG.native_gate_nav_mesh = 'deadline'\n")), 1)
        self.assertEqual(self.failures(self.BASE+'X4LAN_CONFIG.native_gate_nav_mesh = false\n'), [])

    def test_the_model_is_eight_or_nine_fields_and_needs_async(self):
        ids = 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        mesh = "X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"
        good = "X4LAN_CONFIG.native_gate_nav_mesh_model = '5000:100:20000:200:2:1800:0:1'\n"
        self.assertEqual(self.failures(self.BASE+ids+mesh+good), [])
        self.assertEqual(self.failures(self.BASE+ids+mesh+"X4LAN_CONFIG.native_gate_nav_mesh_model = '150000:0:1000:150:2:1800:0:1:70'\n"), [])
        self.assertEqual(len(self.failures(self.BASE+ids+"X4LAN_CONFIG.native_gate_nav_mesh = 'sync'\n"+good)), 1)
        for bad in ("'5000:100:20000:200:2:1800:0'", "'5000:100:20000:99:2:1800:0:1'", "'5000:100:20000:200:9:2:0:1'",
                    "'5000:100:20000:200:2:1800:0:2'", '5000', "'a:b:c:d:e:f:g:h'", "'150000:0:1000:150:2:1800:0:1:70:1'"):
            with self.subTest(bad=bad):
                self.assertEqual(len(self.failures(self.BASE+ids+mesh+'X4LAN_CONFIG.native_gate_nav_mesh_model = %s\n' % bad)), 1)

    def test_pose_and_watch_need_the_mesh(self):
        ids = 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        mesh = "X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"
        for extra in ("X4LAN_CONFIG.native_gate_nav_mesh_pose = 'sim'\n", "X4LAN_CONFIG.native_gate_nav_mesh_pose = 'stock'\n",
                      'X4LAN_CONFIG.native_gate_nav_mesh_watch = true\n'):
            with self.subTest(extra=extra):
                self.assertEqual(self.failures(self.BASE+ids+mesh+extra), [])
                self.assertEqual(len(self.failures(self.BASE+ids+extra)), 1)
        self.assertEqual(len(self.failures(self.BASE+ids+mesh+"X4LAN_CONFIG.native_gate_nav_mesh_pose = 'live'\n")), 1)

    def test_the_agreed_release_needs_async_and_the_input_wire(self):
        ids = 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        wire = 'X4LAN_CONFIG.native_gate_clients = 2\n'
        agreed = "X4LAN_CONFIG.native_gate_nav_mesh_release = 'agreed'\n"
        self.assertEqual(self.failures(self.BASE+ids+wire+"X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"+agreed), [])
        self.assertEqual(self.failures(self.BASE+ids+"X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"+
                                       "X4LAN_CONFIG.native_gate_nav_mesh_release = 'model'\n"), [])
        self.assertEqual(len(self.failures(self.BASE+ids+"X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"+agreed)), 1)   # no wire
        self.assertEqual(len(self.failures(self.BASE+ids+wire+"X4LAN_CONFIG.native_gate_nav_mesh = 'sync'\n"+agreed)), 1)
        self.assertGreaterEqual(len(self.failures(self.BASE+ids+wire+agreed)), 1)   # no mesh
        self.assertEqual(len(self.failures(self.BASE+ids+wire+"X4LAN_CONFIG.native_gate_nav_mesh = 'async'\n"+
                                           "X4LAN_CONFIG.native_gate_nav_mesh_release = 'soon'\n")), 1)


# the receipt goes into the check text of every step where the players' split attention does not hold it out
RECEIPT = ("if (cfg.native_gate_nav_mesh=='sync' or cfg.native_gate_nav_mesh=='async') and not satt_local then\n"
           "  local nm=assert(gate.nav_mesh_frame(),'nav mesh receipt unavailable')\n  n=n+1;chunks[n]=nm;")


class MirrorTests(unittest.TestCase):
    def test_stop_reason_registered(self):
        self.assertIn('#define NMESH_STOP_REASON 186u', HEADER)
        self.assertRegex(REGISTRY, r'\n  186 NMESH_STOP_REASON +determinism/navigation/nav_mesh\.h')

    def test_receipt_follows_the_runtime_ids_word_in_the_digest(self):
        # The join runs before rid_frame, so the receipt and the next runtime ID describe the same join.
        at_ids = PROBE.index("chunks[n]='RUNTIME_IDS_1'")
        at_mesh = PROBE.index(RECEIPT)
        self.assertLess(at_mesh, PROBE.index("chunks[n]=nm;len=len+1+#nm"))
        self.assertLess(at_ids, at_mesh)
        gate = code(module(ROOT/'src/native/engine/core/gate.c'))
        self.assertLess(gate.index(code('nmesh_join(stats.completed,NMESH_JOIN_MS)')), gate.index(code('if(!rid_frame(stats.completed))')))
        self.assertLess(gate.index(code('noct_join(stats.completed,NOCT_JOIN_MS)')), gate.index(code('nmesh_join(stats.completed,NMESH_JOIN_MS)')))

    def test_async_sites_are_the_builds_calls_and_pinned(self):
        sites = re.findall(r'\{0x([0-9a-f]+)u,NMESH_(GATHER|PUBLISH|TILE|POST),5\}', code(x4_values(HEADER), True))
        self.assertEqual(sites, [('108bda7', 'GATHER'), ('108b031', 'GATHER'), ('108c628', 'PUBLISH'), ('108c2c5', 'TILE'),
                                 ('108b562', 'TILE'), ('108b65f', 'POST')])
        for block in ('{0x108bb90u,0xc66u,', '{0x108adb0u,0xa98u,', '{0x1088940u,0xd47u,', '{0x108a0f0u,0xad9u,',
                      '{0x150fc10u,0x86u,', '{0x150fd90u,0x82u,', '{0x150f5d0u,0x55u,', '{0x174f310u,0x5u,', '{0x1a0e5c0u,0x11u,'):
            self.assertIn(code(block), code(HEADER))   # the builds hold the six sites; the functions the release calls are pinned
        self.assertIn('#define NMESH_APP_FLAGS 0x6adf9fcu', x4_values(HEADER))
        self.assertIn(code('if(nmesh_resetting())'), code(HEADER))   # a world reset lets a waiting build go (X4's cache clear takes its lock)

    def test_async_window_at_every_session_clients_save_at(self):
        at = PROBE.index('  save_at=function(k,t,mask)')
        save_at = PROBE[at:PROBE.index('\n  end', at)]   # the function's body, whatever else it holds before the window
        self.assertIn("if cfg.native_gate_nav_mesh=='async' then assert(gate.nav_mesh_window(t)==1", save_at)
        self.assertEqual(PROBE.count(RECEIPT), 1)
        self.assertIn('"NMESH_A1:%08x:%llu:%016llx"', HEADER)   # the receipt names the model: another model or mode parts at once
        self.assertIn(code('if(nmesh_mode==NMESH_ASYNC) nmesh_window_set(0,until);'), code(HEADER))   # the joiner's catch-up as in 'sync'

    def test_pins_cover_the_loop_and_its_three_sites(self):
        sites = re.findall(r'\{0x([0-9a-f]+)u,NMESH_(GENERATE|REGENERATE|WAIT_IAT),([56])\}', code(x4_values(HEADER), True))
        self.assertEqual(sites, [('108793c', 'GENERATE', '5'), ('1087a76', 'REGENERATE', '5'), ('10878d9', 'WAIT_IAT', '6')])
        self.assertIn(code('{0x1087810u,0x571u,'), code(HEADER))   # the loop holds all three sites

    def test_builds_close_before_the_load_and_never_time_out_there(self):
        # build162 (footr1/footr2): builds were open until the first join, so the thread slept in X4's build on the busy
        # sets and the first join timed out. Now only the menu (boot phase 0, no tick) lets a take or build run natively;
        # the load's request closes them, a busy ID is deferred at the join, and arming brings an idle thread round.
        self.assertIn(code('if(boot_mode && !boot_phase && !stats.issued) return 1;'), code(HEADER))
        self.assertIn('nmesh_gate_close_locked(NMESH_GATE_FORCED);', HEADER)
        self.assertIn(code('if(mode==NMESH_SYNC || mode==NMESH_ASYNC) ReleaseSemaphore(semaphore,1,NULL);'), code(HEADER))
        self.assertIn('return nmesh_fail("build_busy");', HEADER)
        self.assertIn(code('nmesh_deferred && nmesh_deferred_seq==nmesh_join_seq'), code(HEADER))


if __name__ == '__main__':
    unittest.main()
