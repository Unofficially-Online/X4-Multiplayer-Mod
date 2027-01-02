"""The carry of the sectors one PC decides for (tools/dev/native_gate_probe.lua: ticklog.sector_owner). Two probes share
one folder as two PCs do: each hashes what the other decides for, answers the other's hashes, then takes the other's
answer, and the answer is taken under the scope it was asked for; then the mission scripts hear what happened there. What an
owner tells between two carries, a ship that leaves such a sector too, goes with its input message (ticklog.sector_records).
LuaJIT under lupa with a stand-in gate.own_snap: this proves the order, the scopes and the files, not what own_snap carries."""
from pathlib import Path
import re
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
CARRY = re.search(r'^function ticklog\.sector_owner\(.*?^end$', PROBE, re.S | re.M).group(0)
LOST = re.search(r'^function ticklog\.sector_lost\(.*?^end$', PROBE, re.S | re.M).group(0)
RECORDS = re.search(r'^ticklog\.sector_records=\{.*?^if cfg.native_gate_sector_owner then [^\n]*$', PROBE, re.S | re.M).group(0)
SETTING = re.search(r'^function X4LAN_OWNERS_SETTING\(.*?^end$', PROBE, re.S | re.M).group(0)
MUX = (ROOT / 'tools/dev/native_gate_inputs_core.lua').read_text(encoding='utf-8')
PC = '''
  cfg = {slot='c%d', native_gate_clients=2, token='to-ken', native_gate_sector_owner=%s}
  rows, ops, scope, place, turns, turn, asked = {}, {}, '-', nil, {}, '', {}
  ticklog = {write=function(row) rows[#rows+1]=row end}
  gate = {own_snap=function(op, tick, text, wait)
    if op==8 then scope=text; if text~='-' then asked[#asked+1]=text end; return 'role=scope tick='..tick..' sectors='..(owned[text] or 0)..' found='..(found or 1) end
    if op==19 then shares=(shares or 0)+1; if tick<(known or 0) then return nil,'share' end
      return 'role=share tick='..tick..' sectors='..(ruled or 0)..' owned='..(ruled or 0)..(far and ' far=1' or '') end
    if op==20 then place=text; return not noplace and 'role=pieces' or nil end
    if op==21 then turns[#turns+1]=tick..' '..text; return turn,'turns_lost' end
    if op==24 then if sums==false then return nil,'no_sector' end; return sums and sums..' '..text or '' end
    if op==26 then return lost or '' end
    ops[#ops+1]=op..' '..scope..' '..text
    if op==failing then return nil,'no_file' end
    return 'role=ok'
  end}
'''


class SectorOwner(unittest.TestCase):
    def pc(self, slot, owned, setting="{dir='X:/carry'}"):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('owned={%s}' % ','.join("['@%d']=%d" % pair for pair in owned.items()))
        lua.execute(PC % (slot, setting))
        lua.execute(CARRY)
        lua.execute(LOST)
        return lua

    def ops(self, lua):
        return list(lua.globals().ops.values())

    def test_reader_hashes_then_admits_and_owner_answers_at_the_same_names(self):
        owner, reader = self.pc(1, {1: 1}), self.pc(2, {1: 1})
        for lua in (owner, reader):
            for tick in (1, 599, 600, 601):
                lua.globals().ticklog.sector_owner(tick)
        name = 'X:/carry/sector-token-600-1-1-2.bin'
        events = 'X:/carry/sector-token-600-1-1-events.bin'
        holds = 'X:/carry/sector-token-600-1-1-holds.bin'
        self.assertEqual(self.ops(reader), ['5 @1 ' + name, '4 @1 ' + name, '18 @1 ' + holds, '13 @1 ' + events,
                                            '16 - -'])
        self.assertEqual(self.ops(owner), ['6 @1 ' + name, '17 @1 ' + holds, '12 @1 ' + events, '13 @1 ' + events,
                                           '16 - -'])
        self.assertEqual(owner.globals().scope, '-')

    def test_the_rule_waits_for_the_players_places_and_shares_once(self):
        lua = self.pc(1, {1: 78, 2: 71})
        lua.execute('known, ruled = 3, 149')
        for tick in range(1, 40):
            lua.globals().ticklog.sector_owner(tick)
        self.assertEqual(lua.globals().shares, 3)
        self.assertEqual(list(lua.globals().rows.values())[:2],
                         ['SECTOR_OWNER_SHARE role=share tick=3 sectors=149 owned=149',
                          'SECTOR_OWNER_ARMED sectors=149 every=600 tick=3'])
        lua = self.pc(1, {})
        lua.execute('known = 99')
        with self.assertRaisesRegex(Exception, 'cannot be shared out at 30'):
            lua.globals().ticklog.sector_owner(30)

    def test_there_is_room_for_a_universe_with_mods_in_every_table(self):
        """X4 with all it can be bought with has 152 sectors, a mod adds more; Rust, C and the text for whoever joins have the same room."""
        native = ROOT / 'src/native'
        plan = (native / 'rust/engine/perf/sector_owner/plan.rs').read_text(encoding='utf-8')
        snap = (native / 'engine/session/own_snap/own_snap.h').read_text(encoding='utf-8')
        room = int(re.search(r'const NAMED_MAX: usize = (\d+);', plan)[1])
        self.assertGreaterEqual(room, 512)
        self.assertEqual(int(re.search(r'#define OWN_SNAP_SCOPE_MAX (\d+)u', snap)[1]), room)
        self.assertIn('unsigned char joins[OWN_SNAP_SCOPE_MAX + 64]', snap)
        self.assertLess(room, 1 << 16)
        self.assertIn('hints: [AtomicU16; HINTS]', plan)

    def test_every_pc_knows_from_the_first_step_on_where_a_ship_that_leaves_is_told(self):
        for slot in (1, 2):
            lua = self.pc(slot, {1: 1})
            lua.globals().ticklog.sector_owner(0)
            self.assertEqual(lua.globals().place, 'X:/carry/sector-token-piece-')
        lua = self.pc(1, {1: 1})
        lua.execute('noplace=true')
        with self.assertRaisesRegex(Exception, 'no place for a ship'):
            lua.globals().ticklog.sector_owner(0)
        lua = self.pc(1, {}, 'nil')
        lua.globals().ticklog.sector_owner(0)
        self.assertIsNone(lua.globals().place)

    def test_two_owners_answer_before_they_admit(self):
        ops = [op.split()[:2] for op in self.carry(self.pc(1, {1: 78, 2: 71}))]
        self.assertEqual(ops, [['5', '@2'], ['6', '@1'], ['4', '@2'], ['17', '@1'], ['18', '@2'], ['12', '@1'],
                               ['13', '@1'], ['13', '@2'], ['16', '-']])

    def test_a_spread_carry_goes_on_after_every_step_and_the_stop_stays_for_the_rest(self):
        lua = self.pc(2, {1: 1}, "{dir='X:/carry',every=600,spread=true}")
        lua.execute("for tick=0,2 do ticklog.sector_owner(tick) end; turn='sector=16 owner=1'; ticklog.sector_owner(3)")
        self.assertEqual(list(lua.globals().turns.values()), ['0 600 2', '1 600 2', '2 600 2', '3 600 2'])
        self.assertEqual(lua.globals().rows[1], 'SECTOR_OWNER_ARMED sectors=1 every=600 tick=0 spread=1')
        rows = [row for row in lua.globals().rows.values() if row.startswith('SECTOR_OWNER_TURN')]
        self.assertEqual(rows, ['SECTOR_OWNER_TURN tick=3 sector=16 owner=1'])
        lua.execute("turn='sector=17 owner=1\\nsector=16 from=2'; ticklog.sector_owner(4)")
        lua.execute("turn='\\nsector=17 from=2'; ticklog.sector_owner(5); turn=''")
        self.assertEqual(list(lua.globals().rows.values())[-3:],
                         ['SECTOR_OWNER_TURN tick=4 sector=17 owner=1', 'SECTOR_OWNER_CHECK tick=4 sector=16 from=2',
                          'SECTOR_OWNER_CHECK tick=5 sector=17 from=2'])
        self.assertEqual(self.ops(lua), [])
        lua.execute('ticklog.sector_owner(600)')
        self.assertEqual([op.split()[0] for op in self.ops(lua)], ['5', '4', '18', '13', '16'])
        lua.execute('turn=nil')
        with self.assertRaisesRegex(Exception, 'a sector turn failed at 601 turns_lost'):
            lua.globals().ticklog.sector_owner(601)
        lua = self.pc(2, {1: 1})
        lua.globals().ticklog.sector_owner(0)
        self.assertEqual(list(lua.globals().turns.values()), [])

    def test_what_is_lost_makes_this_pcs_word_its_own_from_then_on(self):
        lua = self.pc(2, {}, "{every=600,spread=true,lane=true}")
        lua.execute("far=true; for tick=0,2 do ticklog.sector_owner(tick) end")
        self.assertIsNone(lua.globals().ticklog.lost_word)
        lua.execute("lost='lost rec=0 bu=1'; ticklog.sector_owner(3); ticklog.sector_owner(4); lost='lost rec=0 bu=2'; ticklog.sector_owner(5)")
        self.assertEqual(lua.globals().ticklog.lost_word, 'SECTOR_LOST_1:c2')
        self.assertEqual([row for row in lua.globals().rows.values() if 'SECTOR_LOST' in row],
                         ['WARN SECTOR_LOST first tick=3 lost rec=0 bu=1', 'SECTOR_LOST tick=5 lost rec=0 bu=2'])
        lua.execute("lost=''; ticklog.sector_owner(6); ticklog.sector_owner(7)")   # a way that was shut is free again
        self.assertIsNone(lua.globals().ticklog.lost_word)
        self.assertEqual([row for row in lua.globals().rows.values() if 'SECTOR_LOST' in row][2:], ['SECTOR_LOST over tick=6'])
        lua.execute("lost='lost rec=0 bu=2'; ticklog.sector_owner(8)")
        self.assertEqual(lua.globals().ticklog.lost_word, 'SECTOR_LOST_1:c2')
        lua.execute("lost=''; ticklog.sector_owner(9); rows={}; lost=nil")
        lua.execute("for tick=10,203 do lost='lost rec='..tick; ticklog.sector_owner(tick) end")
        self.assertEqual(len([row for row in lua.globals().rows.values() if 'SECTOR_LOST' in row]), 47)   # 50 in the session
        lua = self.pc(1, {}, 'nil')   # nobody owns a sector: nothing asks
        lua.execute("lost='lost rec=1'; ticklog.sector_owner(0)")
        self.assertIsNone(lua.globals().ticklog.lost_word)

    def test_with_check_a_sector_handed_over_tells_its_sums_and_nothing_stops(self):
        for setting, sums, row in (("spread=true,check=true", "'role=sums sector=16'", ['role=sums sector=16 600']),
                                   ("spread=true,check=true", 'nil', []), ("spread=true", "'role=sums sector=16'", []),
                                   ("spread=true,check=true", 'false', ['tick=3 failed=no_sector'])):
            lua = self.pc(1, {}, "{dir='X:/carry',%s}" % setting)
            lua.execute('far=true;sums=' + sums)
            lua.globals().ticklog.sector_owner(3)
            rows = [r for r in lua.globals().rows.values() if r.startswith('SECTOR_OWNER_SUMS')]
            self.assertEqual(rows, ['SECTOR_OWNER_SUMS ' + r for r in row])

    def test_every_sharing_game_says_who_works_out_which_sector_when_that_is_news(self):
        for setting in ('{every=600,spread=true,lane=true}', "{dir='X:/carry',every=600,spread=true,check=true}"):
            lua = self.pc(1, {}, setting)
            lua.execute('''far=true; said={[1]='known=153 owned=0', [3]='known=153 owned=2 a5c/1 98fcb/2'}
              gate.path_parallel_status=function(kind) if kind=='owners' then return said[asking] or '' end end
              for tick=0,4 do asking=tick; ticklog.sector_owner(tick) end''')
            self.assertEqual([r for r in lua.globals().rows.values() if r.startswith('SECTOR_OWNERS')],
                             ['SECTOR_OWNERS tick=1 known=153 owned=0', 'SECTOR_OWNERS tick=3 known=153 owned=2 a5c/1 98fcb/2'])
        lua.execute("gate.path_parallel_status=function() return 'armed=1' end; ticklog.sector_owner(5)")       # an older gate
        self.assertEqual([r for r in lua.globals().rows.values() if 'tick=5' in r], [])

    def test_owners_that_come_later_need_the_turns_from_the_start(self):
        lua = self.pc(1, {}, "{every=600,spread=true,lane=true}")
        lua.execute("far, ruled = true, 149; for tick=0,2 do ticklog.sector_owner(tick) end")
        self.assertEqual(lua.globals().rows[2], 'SECTOR_OWNER_ARMED sectors=0 far=1 every=600 tick=0 spread=1 lane=1')
        self.assertEqual(list(lua.globals().turns.values()), ['0 600 2', '1 600 2', '2 600 2'])

    def test_a_players_coordination_points_go_by_records_when_the_session_says_so(self):
        """Row 489: the switch is off unless the session has it, and goes to the gate once, when the sectors have owners."""
        for more, ops, rows in (('', [], []), ('cfg.native_gate_sector_points=true;', ['22 - points'], ['SECTOR_POINTS on=1 tick=0']),
                                ("cfg.native_gate_sector_points='x4';", ['22 - points:x4'], ['SECTOR_POINTS on=2 tick=0'])):
            lua = self.pc(1, {}, "{every=600,spread=true,lane=true}")
            lua.execute(more + "far, ruled = true, 149; for tick=0,2 do ticklog.sector_owner(tick) end")
            self.assertEqual([op for op in self.ops(lua) if op.startswith('22 ')], ops)
            self.assertEqual([row for row in lua.globals().rows.values() if row.startswith('SECTOR_POINTS')], rows)

    def test_somebody_who_joins_late_asks_for_no_sector_before_the_turns(self):
        # line-late2-0514: each question before the first turn counted as a sector lost, and the join was refused in its first step
        lua = self.pc(2, {}, "{every=600,spread=true,lane=true}")
        lua.execute("far, ruled = true, 153; ticklog.sector_owner(4414)")
        self.assertEqual(list(lua.globals().asked.values()), [])
        self.assertEqual(list(lua.globals().turns.values()), ['4414 600 2'])
        near = self.pc(2, {1: 1}, "{every=600,spread=true,lane=true}")
        near.execute("ticklog.sector_owner(4414)")
        self.assertEqual(list(near.globals().asked.values())[:2], ['@1', '@2'])

    def test_the_rule_that_changes_owners_needs_no_second_setting(self):
        lua = LuaRuntime()
        lua.execute(SETTING)
        ask = lua.eval("""function(own, row)
          local set = X4LAN_OWNERS_SETTING(own, {own_snap=row and function(op, tick) return op==23 and tick==0 and row or nil end})
          return set and tostring(set.dir)..' '..tostring(set.every)..' '..tostring(set.spread)..' '..tostring(set.lane) or nil end""")
        far = 'role=whole tick=0 whole=1 joins=0 far=1'
        self.assertEqual(ask(None, far), 'nil 600 true true')
        self.assertIsNone(ask(None, far[:-len(' far=1')]))
        self.assertIsNone(ask(None, None))                                                       # an older gate
        self.assertEqual(ask(lua.eval("{dir='X:/carry',every=120}"), far), 'X:/carry 120 nil nil')

    def test_every_pc_tells_the_events_in_the_same_order(self):
        gone = [[op for op in self.carry(self.pc(slot, {1: 78, 2: 71})) if op.startswith('13 ')] for slot in (1, 2)]
        self.assertEqual(gone[0], gone[1])
        self.assertEqual(len(gone[0]), 2)

    def test_scripts_look_again_after_the_last_event_and_without_a_sector_named(self):
        for slot in (1, 2):
            ops = self.carry(self.pc(slot, {1: 78, 2: 71}))
            self.assertEqual(ops[-1], '16 - -')
            self.assertEqual(sum(op.startswith('16 ') for op in ops), 1)

    def test_check_compares_once_more_and_admits_nothing(self):
        ops = [op.split()[0] for op in self.carry(self.pc(2, {1: 1}, "{dir='X:/carry',check=true}"))]
        self.assertEqual(ops, ['5', '4', '18', '13', '16', '5'])

    def carry(self, lua):
        lua.globals().ticklog.sector_owner(600)
        return self.ops(lua)

    def test_nothing_without_owners(self):
        self.assertEqual(self.carry(self.pc(1, {}, 'nil')), [])

    def test_a_sector_the_universe_does_not_have_stops_the_session(self):
        lua = self.pc(1, {1: 1})
        lua.execute('found=0')
        with self.assertRaisesRegex(Exception, 'names a sector this universe does not have'):
            lua.globals().ticklog.sector_owner(1)

    def test_owners_without_a_folder_and_a_failed_carry_stop_the_session(self):
        with self.assertRaisesRegex(Exception, 'native_gate_sector_owner.dir'):
            self.carry(self.pc(1, {1: 1}, 'nil'))
        lua = self.pc(2, {1: 1})
        lua.execute('failing=4')
        with self.assertRaisesRegex(Exception, 'sector carry failed at 600 op=4 no_file'):
            self.carry(lua)

    def records(self, setting="{dir='X:/carry'}"):
        lua = self.pc(1, {1: 1}, setting)
        lua.execute(MUX)
        lua.execute('''
          mux = X4LAN_INPUT_MUX_CORE.mux(function() end); X4LAN_NATIVE_INPUTS = mux
          function input_section(name, owner, adapter) mux.register(name, owner, adapter) end
          told, asked, heard = {}, {}, {}
          gate.own_snap = function(op, tick, text)
            if op==14 and text=='refused' then refused=tick; return 'role=refused' end
            if op==14 then asked[#asked+1]=tonumber(text); if tick==9 then return nil,'records_lost' end; return told[tick] or '' end
            assert(op==15); heard[#heard+1]=tick..' '..text
            if text:find('ff') then return nil,'records_go' end
            return 'role=records tick='..tick..' done=3'..(crossed or '')
          end''')
        lua.execute(RECORDS)
        return lua

    def test_what_an_owner_tells_reaches_every_slot_in_order_with_the_inputs(self):
        lua = self.records()
        lua.execute("told[5]='01400105'; blob=mux.proposal(5); empty=mux.proposal(6); "
                    "receipt=mux.apply(7,{blob,'',blob},3,1); quiet=mux.apply(8,{'','',''},3,1)")
        g = lua.globals()
        self.assertEqual(list(g.heard.values()), ['7 01400105,,01400105'])
        self.assertIn('done=3', g.receipt)
        self.assertNotIn('done', g.quiet)
        self.assertEqual(g.empty, '')
        self.assertTrue(all(0 < room <= 480 for room in g.asked.values()))

    def test_a_ship_that_crossed_has_a_row(self):
        lua = self.records()
        lua.execute("mux.apply(7,{mux.proposal(7)},1,1); told[8]='01'; crossed=' ship=1f objects=9 parts=0a.0b'; "
                    "receipt=mux.apply(8,{mux.proposal(8)},1,1)")
        rows = [row for row in lua.globals().rows.values() if row.startswith('SECTOR_OWNER_CROSSED')]
        self.assertEqual(rows, ['SECTOR_OWNER_CROSSED tick=8 ship=1f objects=9 parts=0a.0b'])
        self.assertNotIn('ship', lua.globals().receipt)

    def test_how_ships_flew_here_before_they_were_put_has_a_row(self):
        lua = self.records()
        lua.execute("mux.apply(7,{mux.proposal(7)},1,1); told[8]='01'; "
                    "crossed=' was=1f nav=0a0b was=2e nav=0c0d ship=1f had=01 due=02 ship=1f objects=9 parts=0a.0b'; "
                    "mux.apply(8,{mux.proposal(8)},1,1)")
        rows = [row for row in lua.globals().rows.values() if row.startswith('SECTOR_OWNER_')]
        self.assertEqual(rows, ['SECTOR_OWNER_CROSSED tick=8 ship=1f had=01 due=02 ship=1f objects=9 parts=0a.0b',
                                'SECTOR_OWNER_WAS tick=8 was=1f nav=0a0b was=2e nav=0c0d'])

    def test_a_test_that_asks_for_it_is_stopped_by_name(self):
        """X4MP_SECTOR_LOST=N: the doors refuse once more than N are lost, a player's session never (perf/sector_owner/lacks.rs)."""
        lua = self.records()
        with self.assertRaisesRegex(Exception, 'sector records failed at 9 records_lost'):
            lua.execute('mux.proposal(9)')
        with self.assertRaisesRegex(Exception, 'sector records refused at 10 records_go'):
            lua.execute("told[10]='01ff'; mux.apply(10,{mux.proposal(10)},1,1)")

    def test_records_go_before_the_id_cells_and_none_is_thrown_away(self):
        lua = self.records()
        lua.execute('''
          order = {}
          mux.register('ids', 'ids', {proposal=function(tick, budget) order[#order+1]='ids '..budget end})
          told[5]='01'..string.rep('4001', 20); mux.proposal(5)''')
        self.assertEqual(list(lua.globals().order.values()), ['ids %d' % (2 * (240 - 2 - 2 - 41 - 2))])
        self.assertEqual(lua.eval("table.concat(mux.priority,' ')"),
                         'join save stock ui ffi pilot orders hits chat navmesh octree mapview hybrid ids')
        lua.execute("told[6]='01'..string.rep('40', 238); mux.proposal(6)")   # it is lost, and the line goes on
        self.assertEqual(lua.globals().refused, 6)
        self.assertIn('WARN SECTOR_RECORDS no_room tick=6 why=overflow', list(lua.globals().rows.values()))
        lua.execute("asked={}; ticklog.sector_records.proposal(7,-4); ticklog.sector_records.proposal(8,26)")
        self.assertEqual(list(lua.globals().asked.values()), [0, 26])
        lua = self.records("{dir='X:/carry'},native_gate_input_priority={}")
        self.assertRegex(lua.eval("table.concat(mux.priority,' ')"), 'ids hybrid$')

    def test_no_section_without_owners(self):
        lua = self.records('nil')
        self.assertEqual(lua.eval('mux.names()'), '')


if __name__ == '__main__':
    unittest.main()
