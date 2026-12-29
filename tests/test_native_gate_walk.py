"""The closed-loop walker of the on-foot tests (native_gate_ui_replay_core.lua: K.walker, ops walk_to / walk_route /
walk_trail).

Covers the Lua under LuaJIT against a simulated body, not the game: a body that answers its keys some steps late (the
pilot delay), at another step rate (the dynamic 20..60 steps a second), with a turn key that speeds up while held and
either turn sense, walls it slides along, a door, a pillar and a closed box. The walk must arrive within its tolerance
on every such body, or fail at once with its reason; the ops read and press for this client's own slot (1, 2, 3, 8).
A mocked test is not evidence of the game's behaviour: the live route checks are action_tests.py walkcheck."""
from pathlib import Path
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
CORE = (ROOT/'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')

SIM = r'''
-- A body on foot: keys pressed at step i act from step i+lat; a step lasts dt seconds.
function make_sim(o)
  local S={x=o.x or 0,z=o.z or 0,yaw=o.yaw or 0,dt=o.dt or 1/30,lat=o.lat or 3,sign=o.sign or 1,boxes=o.boxes or {},
    pressed={},queue={},applied={},hold=0,vf=0,vs=0,n=0,inside=0,radius=0.3,presses=0}
  if o.door then S.door=o.door;S.boxes[#S.boxes+1]=o.door.box;o.door.slot=#S.boxes end
  function S.key(id,on) S.presses=S.presses+1;S.pressed[id]=on and true or nil end
  function S.pose() return {x=S.x,y=0,z=S.z,yaw=S.yaw} end
  local function blocked(x,z)
    for _,b in ipairs(S.boxes) do
      if x>b[1]-S.radius and x<b[3]+S.radius and z>b[2]-S.radius and z<b[4]+S.radius then return true end
    end
    return false
  end
  S.blocked=blocked
  function S.advance()
    S.n=S.n+1
    local snap={};for k,v in pairs(S.pressed) do snap[k]=v end
    S.queue[S.n+S.lat]=snap
    S.applied=S.queue[S.n] or S.applied
    S.queue[S.n]=nil
    local a=S.applied
    local turn=(a[29] and 1 or 0)-(a[28] and 1 or 0)
    if turn~=0 then
      S.hold=S.hold+S.dt
      local omega=math.min(7.0,0.5+30*S.hold)
      S.yaw=(S.yaw+S.sign*turn*omega*S.dt+math.pi)%(2*math.pi)-math.pi
    else S.hold=0 end
    local tf=(a[26] and 1.8 or 0)-(a[27] and 1.2 or 0)
    local ts=(a[33] and 1.2 or 0)-(a[32] and 1.2 or 0)
    local acc=9*S.dt
    -- a door (o.door = {box, cx, cz, secs}): opens once the body has stood within 1 m of it for secs, shuts when it is 2 m away
    if S.door then
      local D=S.door
      local near=math.sqrt((S.x-D.cx)^2+(S.z-D.cz)^2)
      if near<1.0 then D.t=(D.t or 0)+S.dt else D.t=0 end
      if D.t>=D.secs and not D.open then D.open=true;S.boxes[D.slot]={0,0,0,0} end
      if near>2.0 and D.open then D.open=false;S.boxes[D.slot]=D.box end
    end
    S.vf=S.vf+math.max(-acc,math.min(acc,tf-S.vf))
    S.vs=S.vs+math.max(-acc,math.min(acc,ts-S.vs))
    local fx,fz=math.sin(S.yaw),math.cos(S.yaw)
    local rx,rz=fz,-fx
    local dx,dz=(fx*S.vf+rx*S.vs)*S.dt,(fz*S.vf+rz*S.vs)*S.dt
    -- slide: each axis on its own, a blocked one dropped
    if not blocked(S.x+dx,S.z) then S.x=S.x+dx end
    if not blocked(S.x,S.z+dz) then S.z=S.z+dz end
    if blocked(S.x,S.z) then S.inside=S.inside+1 end
  end
  return S
end
-- Walk until done (or max steps); answers the last row, the steps taken and every row.
function run_walk(S,legs,opts,max)
  local K=X4LAN_UI_REPLAY_CORE
  local W=K.walker({pose=S.pose,key=S.key,where=function() return 'room=sim' end},legs,opts)
  local rows={}
  for i=1,max do
    local row=W.step()
    if row then rows[#rows+1]=row end
    if W.done then break end
    S.advance()
  end
  if not W.done then local row=W.timeout();rows[#rows+1]=row end
  return W,rows
end
'''


def lua_runtime():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(CORE)
    lua.execute(SIM)
    return lua


def walk(lua, sim, legs, opts, steps=20000):
    lua.execute('S=make_sim(%s)' % sim)
    lua.execute('W,ROWS=run_walk(S,%s,%s,%d)' % (legs, opts, steps))
    g = lua.globals()
    rows = [g.ROWS[i] for i in range(1, len(g.ROWS) + 1)]
    return g.W, g.S, rows


def dist(s, x, z):
    return ((s.x - x) ** 2 + (s.z - z) ** 2) ** 0.5


class WalkerOpenRoomTests(unittest.TestCase):
    """A place across an open room: every step rate, input delay and turn sense arrives within its tolerance, the keys
    let go at the end; the time it takes stays a function of the body, not of the rate."""

    def test_every_rate_delay_and_sense_arrives(self):
        for hz in (20, 30, 60):
            for lat in (1, 3, 7):
                for sign in (1, -1):
                    with self.subTest(hz=hz, lat=lat, sign=sign):
                        lua = lua_runtime()
                        W, S, rows = walk(lua, '{yaw=2.0,dt=1/%d,lat=%d,sign=%d}' % (hz, lat, sign),
                                          '{{x=5,z=7}}', '{tol=0.4}')
                        self.assertTrue(W.ok, rows[-3:])
                        self.assertTrue(rows[-1].startswith('there after='), rows[-1])
                        self.assertLessEqual(dist(S, 5, 7), 0.4)
                        self.assertLess(S.n / hz, 40.0, 'seconds of game time')
                        self.assertEqual(sum(1 for v in S.pressed.values() if v), 0)

    def test_a_learned_model_is_kept_and_the_second_walk_is_not_slower(self):
        lua = lua_runtime()
        lua.execute('M=X4LAN_UI_REPLAY_CORE.walk_model(2)')
        W, S, rows = walk(lua, '{yaw=-2.5,dt=1/25,lat=4}', '{{x=-6,z=3}}', '{tol=0.4,model=M}')
        first = S.n
        self.assertTrue(W.ok, rows[-2:])
        M = lua.globals().M
        self.assertEqual(M.lat, 5)     # the delay of 4 steps, read at the step after
        self.assertIsNotNone(M.v)
        W, S, rows = walk(lua, '{yaw=-2.5,dt=1/25,lat=4}', '{{x=-6,z=3}}', '{tol=0.4,model=M}')
        self.assertTrue(W.ok, rows[-2:])
        self.assertLessEqual(S.n, first + 20)

    def test_faces_the_given_way_at_the_end(self):
        lua = lua_runtime()
        W, S, rows = walk(lua, '{yaw=0,dt=1/30,lat=3}', '{{x=0,z=4}}', '{tol=0.4,face={x=10,z=4}}')
        self.assertTrue(W.ok, rows[-2:])
        import math
        want = math.atan2(10 - S.x, 4 - S.z)
        self.assertLess(abs((S.yaw - want + math.pi) % (2 * math.pi) - math.pi), 0.1)

    def test_a_turn_of_more_than_half_a_circle_is_not_read_as_the_other_way_round(self):
        # The model has learned from short turns only (the key speeds up while held): its first large turn goes past half a
        # circle. Read from its two ends alone that is a turn the other way round: the turn sense flipped, the next turn went
        # wrong and flipped it back, for ever ('cannot_aim', md-0294g-oberth-3c4).
        for sense in (1, -1):
            for yaw in (-2.23, 2.23):
                with self.subTest(sense=sense, yaw=yaw):
                    lua = lua_runtime()
                    lua.execute('M=X4LAN_UI_REPLAY_CORE.walk_model(2);M.sign=%d;M.lat=6;M.turn[1]=0.038;M.rate=0.21' % sense)
                    W, S, rows = walk(lua, '{yaw=%s,dt=1/20,lat=6,sign=%d}' % (yaw, sense), '{{x=0,z=3}}', '{tol=0.4,model=M}')
                    self.assertTrue(W.ok, rows[-2:])
                    self.assertEqual(lua.globals().M.sign, sense)
                    self.assertEqual(lua.globals().M.flips, 0)

    def test_already_there_ends_at_once(self):
        lua = lua_runtime()
        W, S, rows = walk(lua, '{x=1,z=1}', '{{x=1.1,z=1}}', '{tol=0.4}')
        self.assertTrue(W.ok)
        self.assertEqual(S.presses, 0)


class WalkerRouteTests(unittest.TestCase):
    """A route through a door 1.2 m wide in a wall (rooms A and B), each leg's row, at every rate."""

    WALL = '{{-10,9.8,-0.6,10.2},{0.6,9.8,10,10.2}}'

    def test_route_through_a_door(self):
        for hz, lat in ((20, 2), (30, 3), (60, 8)):
            with self.subTest(hz=hz, lat=lat):
                lua = lua_runtime()
                W, S, rows = walk(lua, '{x=-3,z=2,yaw=1.0,dt=1/%d,lat=%d,boxes=%s}' % (hz, lat, self.WALL),
                                  '{{x=0,z=9.2},{x=0,z=10.8},{x=3,z=14}}', '{tol=0.4,pass=0.5}')
                self.assertTrue(W.ok, rows[-3:])
                legs = [r for r in rows if r.startswith('leg ')] + [rows[-1].split(' | ')[-1]]
                self.assertEqual([r.split()[1] for r in legs], ['n=1/3', 'n=2/3', 'n=3/3'], legs)
                self.assertGreater(S.z, 10.2)
                self.assertEqual(S.inside, 0)

    def test_a_straight_line_into_the_wall_is_got_round_or_fails_loudly(self):
        # the place is behind the wall, off the door: no route given
        lua = lua_runtime()
        W, S, rows = walk(lua, '{x=4,z=8,yaw=0,dt=1/30,lat=3,boxes=%s}' % self.WALL, '{{x=4,z=12}}', '{tol=0.4}', 40000)
        self.assertFalse(W.ok)
        self.assertTrue(rows[-1].startswith('walk_failed why=stuck_'), rows[-1])
        for part in ('at=', 'yaw=', 'target=4.00/12.00', 'd=', 'best=', 'where=room=sim', 'model=lat='):
            self.assertIn(part, rows[-1])
        self.assertTrue(any(r.startswith('walk_blocked') for r in rows))
        self.assertEqual(sum(1 for v in S.pressed.values() if v), 0)


class WalkerObstacleTests(unittest.TestCase):
    """A pillar on the straight line: backed off, side-stepped, arrived. A closed box: a loud failure in bounded time."""

    def test_pillar_on_the_way(self):
        for hz in (20, 45):
            with self.subTest(hz=hz):
                lua = lua_runtime()
                W, S, rows = walk(lua, '{x=0,z=0,yaw=0,dt=1/%d,lat=3,boxes={{-0.3,3,0.3,3.6}}}' % hz, '{{x=0,z=7}}', '{tol=0.4}')
                self.assertTrue(W.ok, rows[-4:])
                self.assertEqual(S.inside, 0)

    def test_a_door_that_opens_late_is_waited_for(self):
        # a corridor 1.6 m wide along -z with a door across it at z=11.5 (wc1, 9 Dec: the Envoy's corridor)
        walls = '{-2.5,6,-2.1,14},{-0.5,6,-0.1,14}'
        for hz in (20, 60):
            with self.subTest(hz=hz):
                lua = lua_runtime()
                W, S, rows = walk(lua, '{x=-1.3,z=13.5,yaw=3.1,dt=1/%d,lat=5,boxes={%s},door={box={-2.1,11.4,-0.5,11.6},cx=-1.3,cz=11.5,secs=1.5}}' % (hz, walls),
                                  '{{x=-1.3,z=8.2}}', '{tol=0.4}')
                self.assertTrue(W.ok, rows[-4:])
                self.assertTrue(any(r.startswith('walk_waits ') for r in rows), rows)
                self.assertEqual(S.inside, 0)

    def test_closed_box_fails_with_its_reason(self):
        lua = lua_runtime()
        box = '{{-3,-3,3,-2.8},{-3,2.8,3,3},{-3,-3,-2.8,3},{2.8,-3,3,3}}'
        W, S, rows = walk(lua, '{x=0,z=0,yaw=0.3,dt=1/30,lat=3,boxes=%s}' % box, '{{x=0,z=8}}', '{tol=0.4}', 40000)
        self.assertFalse(W.ok)
        self.assertRegex(rows[-1], r'^walk_failed why=stuck_\w+ ')
        self.assertLess(S.n, 6000)

    def test_no_place_fails_after_its_wait(self):
        lua = lua_runtime()
        lua.execute('''W=X4LAN_UI_REPLAY_CORE.walker({pose=function() return nil end,key=function() end},{{x=1,z=1}},{})
          for i=1,400 do R=W.step() or R if W.done then break end end''')
        self.assertTrue(lua.globals().R.startswith('walk_failed why=no_pose'))

    def test_out_of_time_is_loud(self):
        lua = lua_runtime()
        W, S, rows = walk(lua, '{yaw=0,dt=1/30,lat=3}', '{{x=0,z=40}}', '{tol=0.4}', 50)
        self.assertTrue(rows[-1].startswith('walk_failed why=out_of_time'), rows[-1])
        self.assertEqual(sum(1 for v in S.pressed.values() if v), 0)


class WalkOpTests(unittest.TestCase):
    """The ops through K.script with a mocked gate: the own slot's place read in the given space, the keys injected as the
    slot's recorded walking inputs; a failure stops a chain at once (why=NAME:error)."""

    HARNESS = r'''
      ffi=require('ffi')
      function harness(own,space,sim)
        local injected,asked={},{}
        local gate={pilot_stock_inject=function(kind,id,v) injected[#injected+1]=kind..':'..id..'='..v;sim.key(id,v==1);return 1 end,
          pilot_foot_place=function(k,where) asked[#asked+1]=k..'@'..string.format('%.0f',where)
            if k~=own then return nil end local p=sim.pose();return p.x,0,p.z,math.sin(p.yaw),math.cos(p.yaw) end,
          pilot_ship=function(k) return 4242 end}
        local tools={gate=gate,own_slot=own,env={},C={},elev_ships={[own]='777'}}
        return tools,injected,asked
      end
      function run_plan(tools,plan,sim,max)
        local K=X4LAN_UI_REPLAY_CORE
        local by=K.script(plan,0,tools)
        local rows={}
        for t=0,max do
          for _,x in ipairs(by[t] or {}) do
            local ok,r=pcall(x.call,{})
            if r~=nil or not ok then rows[#rows+1]=(ok and '' or 'ERROR ')..tostring(r) end
          end
          sim.advance()
        end
        return rows
      end
    '''

    def test_every_slot_walks_its_own_player(self):
        for own in (1, 2, 3, 8):
            with self.subTest(slot=own):
                lua = lua_runtime()
                lua.execute(self.HARNESS)
                lua.execute("S=make_sim({yaw=1,dt=1/30,lat=3});T,INJ,ASK=harness(%d,'elev:%d',S)" % (own, own))
                lua.execute("ROWS=run_plan(T,{{0,'walk_to','elev:%d',2,6,0.4,3000}},S,3000)" % own)
                g = lua.globals()
                rows = list(g.ROWS.values())
                self.assertTrue(rows[0].startswith('walks walk_to'), rows[0])
                self.assertTrue(any(r.startswith('there after=') for r in rows), rows[-3:])
                self.assertEqual({a.split('@')[0] for a in g.ASK.values()}, {str(own)})
                self.assertEqual({a.split('@')[1] for a in g.ASK.values()}, {'777'})
                self.assertTrue(all(i.startswith('state:') for i in g.INJ.values()))

    def test_route_op_and_face(self):
        lua = lua_runtime()
        lua.execute(self.HARNESS)
        lua.execute("S=make_sim({yaw=0,dt=1/40,lat=5});T,INJ,ASK=harness(2,'elev:2',S)")
        lua.execute("ROWS=run_plan(T,{{0,'walk_route','elev:2',{0,3,2,5,2,8},0.4,4000,5,8,0.6}},S,4000)")
        rows = list(lua.globals().ROWS.values())
        there = [r for r in rows if r.startswith('there')]
        self.assertEqual(len(there), 1, rows[-3:])
        self.assertEqual(len([r for r in rows if r.startswith('leg ')]), 2)

    def test_a_failed_walk_ends_its_chain_at_once(self):
        lua = lua_runtime()
        lua.execute(self.HARNESS)
        lua.execute("S=make_sim({yaw=0,dt=1/30,lat=3,boxes={{-3,2,3,2.4}}});T,INJ,ASK=harness(2,'elev:2',S)")
        lua.execute('''
          local K=X4LAN_UI_REPLAY_CORE
          C=K.chain(T,{{'w','until','^there','walk_to','elev:2',0,6,0.4,20000},{'after','wait',5}},30000)
          OUT={}
          for i=1,30000 do local r=C.step(i,{}) if r then OUT[#OUT+1]=r end if C.done then STEPS=i break end S.advance() end''')
        g = lua.globals()
        last = list(g.OUT.values())[-1]
        self.assertIn('ok=false walk_failed why=stuck_', last)
        self.assertIn('chain_end ok=false steps=0/2 why=w:error', last)
        self.assertLess(g.STEPS, 8000)

    def test_room_ops_answer_a_change_only(self):
        lua = lua_runtime()
        lua.execute('''
          local K=X4LAN_UI_REPLAY_CORE
          ROOM='436868'
          T={foot_where=function() return 'player=1 room='..ROOM..' walkable=2' end}
          local by=K.script({{0,'room_mark'},{1,'room_changed'},{2,'room_changed'}},0,T)
          A=by[0][1].call({});B=by[1][1].call({});ROOM='1536776';C=by[2][1].call({})''')
        g = lua.globals()
        self.assertEqual((g.A, g.B, g.C), ('room_mark room=436868', 'room_same 436868', 'room_changed from=436868 to=1536776'))



class RouteTableTests(unittest.TestCase):
    """walk_routes.py and the scenario walkcheck: named routes resolve to points of the interior's frame, the chain steps
    are the walk_route op with a loud end, and the plan's Lua text holds them (synthetic; the live check is the run)."""

    def setUp(self):
        import importlib.util
        import sys
        sys.path.insert(0, str(ROOT/'tools/dev'))
        spec = importlib.util.spec_from_file_location('walk_routes', ROOT/'tools/dev/walk_routes.py')
        self.routes = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.routes)

    def test_every_route_names_known_spots(self):
        for interior, spec in self.routes.ROUTES.items():
            self.assertIn(spec['frame'], ('ship', 'station'))
            for name in spec['routes']:
                pts = self.routes.points(interior, name)
                self.assertTrue(pts and all(len(p) == 2 for p in pts), (interior, name))

    def test_steps_carry_the_route_and_its_end(self):
        pts = self.routes.points('ship_gen_m_corvette_01_macro', 'landing_to_gallery')
        self.assertEqual(pts[0], (0.3, 22.5))
        self.assertEqual(pts[-1], (0.6, -0.6))
        step, = self.routes.route_steps('go', 'elev:1', pts, face=(2.5, -0.4))
        self.assertEqual(step[:5], ('go', 'until', '^there', 'walk_route', 'elev:1'))
        self.assertEqual(len(step[5]), 2 * len(pts))
        self.assertEqual(step[8:], (2.5, -0.4, 0.7))
        step, = self.routes.walk_steps('to', 'station', 1.0, 2.0)
        self.assertEqual(step, ('to', 'until', '^there', 'walk_to', 'station', 1.0, 2.0, 0.4, 2400))

    def test_walkcheck_plan(self):
        import action_tests
        import types
        a = types.SimpleNamespace(station='00000000000434b1', interior='ship_gen_m_corvette_01_macro', route_name=None, route=None,
                                  laps=2, tol=0.4, face=None, players='1')
        chain = action_tests.WalkCheck.chain(1, a)
        laps = [s for s in chain if s[0] in ('lap1', 'lap2')]
        self.assertEqual([s[3] for s in laps], ['walk_route', 'walk_route'])
        self.assertEqual(laps[1][5][:2], [0.6, -0.6])        # the way back starts at the route's end
        plan = action_tests.WalkCheck.plan(a)
        self.assertIn((40, 'elev_ship', 1, a.station, a.interior), plan[0])
        self.assertEqual(plan[1][-1][3], [('idle', 'wait', 30)])


if __name__ == '__main__':
    unittest.main()
