"""Missions and conversations of slot 1 (players/missions/ui_missions.h, native_gate_ui_replay families 'missions' and 'conversation',
default off; reports/LOCKSTEP-UI-MISSIONS-20261101.txt).

Covers the Lua half under LuaJIT with a mocked gate: the family bits, mission and offer IDs as cue references in the value codec
(and refused without the families), the conversation wrappers (slot 1 captured, nothing runs before the apply, every client the
same stock call; slots 2+ refused with an info line at most every 90 ticks; the probe's, the simulation's and the apply's own
calls untouched), the natively captured dialog choice decoding as the Lua one, the mission events reaching gate.ui_missions_run,
the accept with its offer as a cue, the frame's rows and receipt part, the scripted ops and the canonical fixture; the real probe
arming the families after the guard; the mirrors (Lua, C, Python, the guard's inventory, the MD fixture); the option checker
and the overlay builder. The native half is tested in C: src/native/engine/players/missions/tests/test_ui_missions.h."""
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest

from native_text import code  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
import test_native_gate_ui_replay as uirep  # noqa: E402
import ui_guard_inventory as inv  # noqa: E402

ENGINE = ROOT/'src/native/engine'
MISSIONS = ENGINE/'players/missions/ui_missions'
MISSIONS_H = (MISSIONS/'c_shared.h').read_text(encoding='utf-8')
MD = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent/'x4-re'))
MASK = 256 + 2048 + 16384      # events, missions, conversation
# The script op 'briefing''s texture (native_gate_ui_replay_core.lua K.FIXTURE_TEXTURE): as long as the stock menu's.
BRIEFING_FIXTURE_TEXTURE = r'x4lan\test\presentations\x4lan_briefing_fixture\x4lan_briefing_recovered\detail_monitor-x4lan_rt_1'
STOCK_BRIEFING_TEXTURE_LENGTH = 98   # the 9.00 widget render target's texture name that the stock briefing menu passes

# Mission and offer IDs 9001.. are MD cues (not components); their reference is the ID and a check of their module.
MOCK = r'''
  gate.ui_replay_local=function() return LOCAL or 0 end
  CUES={['9001']='c0ffee01',['9002']='c0ffee03'}
  gate.ui_missions_cue_ref=function(d) local c=CUES[d];if not c then return nil end;return string.format('%016x',tonumber(d))..c end
  gate.ui_missions_cue_resolve=function(h)
    local d=string.format('%d',tonumber(h:sub(1,16),16))
    if not CUES[d] then return nil,'gone' end
    if CUES[d]~=h:sub(17,24) then FAILED='ui_ref_mismatch';return nil,'mismatch' end
    return d end
  gate.ui_missions_push=function(op,hex) pushed[#pushed+1]={op,hex};return PUSH_RESULT or 1 end
  gate.ui_missions_run=function(slot,hex) mission_runs[#mission_runs+1]=slot..':'..hex;return RUN_OK or 1,RUN_WHAT or 'AbortMission(9001)' end
  gate.ui_missions_rows=function() local r=MIS_ROWS;MIS_ROWS=nil;return r end
  gate.ui_missions_state=function() return MIS_STATE or 'missions=0 offers=1 conversation=1.0' end
  gate.ui_missions_status=function() return 'ui_missions=armed' end
  gate.ui_missions_frame=function() return 'UIMIS_1:o1/c1.0' end
  mission_runs={};notices={}
  env.SignalObject=function(object,param,value,value3) stock_calls[#stock_calls+1]='SignalObject:'..tostring(ids[object])..'/'..tostring(param)..'/'..
    (value~=nil and (type(value)=='userdata' and 'id:'..tostring(ids[value]) or tostring(value)) or 'nil')..
    (value3~=nil and '/'..(type(value3)=='userdata' and 'id:'..tostring(ids[value3]) or tostring(value3)) or '') end
  env.AddUITriggeredEvent=function(screen,control,value)
    local extra=''   -- the replayed conversation start (ConversationStart): its name, actor and parameter
    if type(value)=='table' and value.conversation then
      extra='/'..tostring(value.conversation)..','..(type(value.actor)=='userdata' and 'id:'..tostring(ids[value.actor]) or tostring(value.actor))..
        ','..(type(value.convparam)=='table' and '{'..table.concat(value.convparam,'/')..'}' or tostring(value.convparam))
    end
    stock_calls[#stock_calls+1]='AddUITriggeredEvent:'..screen..'/'..tostring(control)..extra end
  local function conv(name) return function(...)
    local out={};for i=1,select('#',...) do local v=select(i,...)
      out[i]=type(v)=='userdata' and 'id:'..tostring(ids[v]) or type(v)=='table' and '{'..table.concat(v,'/')..'}' or tostring(v) end
    stock_calls[#stock_calls+1]=name..':'..table.concat(out,',') end end
  for _,name in ipairs(X4LAN_UI_REPLAY_CORE.CONVERSATION) do env[name]=conv(name) end
  X4LAN_UI_REPLAY_STOCK=nil
  function missions_session(slot,mask,extra)
    local p={gate=gate,C=C,env=env,log=log,mask=mask,slot_ships=function() return SLOT_SHIPS end,own_slot=slot,
      notify=function(text) notices[#notices+1]=(S and S.tick or 0)..':'..text end}
    for k,v in pairs(extra or {}) do p[k]=v end
    S=X4LAN_UI_REPLAY_CORE.session(p)
    return S
  end
'''


def session(slot, mask=MASK, extra=''):
    lua, g = uirep.client()
    lua.execute(MOCK)
    lua.execute(f'missions_session({slot},{mask}{"," + extra if extra else ""})')
    return lua, g


def double_hex(value):
    import struct
    return struct.pack('<d', value).hex()


class FamilyTests(unittest.TestCase):
    def test_bits_and_the_refusal_text(self):
        lua, _ = uirep.client()
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.families({'missions'})"), 2048)
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.families({'conversation'})"), 16384)
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.families({'events','missions','conversation'})"), MASK)
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.families(true)'), 63)     # true keeps the first families only
        mask, why = lua.eval("X4LAN_UI_REPLAY_CORE.families({'mission'})")
        self.assertIsNone(mask)
        mask, why = lua.eval("X4LAN_UI_REPLAY_CORE.families(1)")
        self.assertTrue(why.endswith('missions, build, assets, conversation, faction, inventory'))

    def test_the_mirrors_agree(self):
        lua, g = uirep.client()
        inputs = (ENGINE/'players/input/pilot_inputs/shared.h').read_text(encoding='utf-8')
        bits = {k: int(v) for k, v in re.findall(r'UIREP_FAMILY_(\w+)=(\d+)', code(inputs, True))}
        self.assertEqual((bits['MISSIONS'], bits['CONVERSATION']), (2048, 16384))
        families = sum(int(v) for v in re.search(r'UIREP_FAMILIES=([\d|]+)', code(inputs, True)).group(1).split('|'))
        self.assertEqual(families & (2048 | 16384), 2048 | 16384)   # implemented (bits: docs/LOCKSTEP-REGISTRY.txt)
        replay = (ENGINE/'presentation/ui/replay/ui_replay/types.h').read_text(encoding='utf-8')
        self.assertIn(code('UIREP_OP_MISSION=0x48,UIREP_OP_CONVERSATION=0x49'), code(replay))
        self.assertEqual((lua.eval('X4LAN_UI_REPLAY_CORE.OP_MISSION'), lua.eval('X4LAN_UI_REPLAY_CORE.OP_CONVERSATION')), (0x48, 0x49))
        # The conversation globals: the wire's numbers are the Lua list's order and the native names.
        types = (ENGINE/'players/missions/ui_missions/types.h').read_text(encoding='utf-8')
        skip = int(re.search(r'#define UIMIS_C_SKIPLINE (\d+)u', types).group(1))
        self.assertEqual((skip, g.X4LAN_UI_REPLAY_CORE.SKIPLINE), (18, 18))
        native = re.search(r'uimis_conv_names\[UIMIS_CONV_KINDS\]=\{"",(.*?)\};', code(MISSIONS_H, True), re.S).group(1)
        self.assertEqual(re.findall(r'"(\w+)"', native), uirep.values(g.X4LAN_UI_REPLAY_CORE.CONVERSATION))
        # Every entry the families take is the guard's, in its group.
        exports = re.findall(r'\{"(\w+)",0x([0-9a-f]+)u\}', re.search(r'uimis_exports\[UIMIS_KINDS\]=\{(.*?)\};', code(MISSIONS_H, True), re.S).group(1))
        self.assertEqual([e[0] for e in exports], ['AbortMission', 'SetActiveMission', 'MissionBriefingInteractButtonClicked', 'StartBriefing', 'StopBriefing'])
        for name, _ in exports:
            self.assertEqual(inv.INVENTORY[('ffi', name)][1], 'missions', name)
        for name in uirep.values(g.X4LAN_UI_REPLAY_CORE.CONVERSATION):
            self.assertEqual(inv.INVENTORY[('lua', name)][1], 'conversation', name)
        # The Python tools know the names; the MD fixture's names are the script's.
        for families in (uirep.options.UI_REPLAY_FAMILIES, uirep.players.UI_REPLAY_FAMILIES):
            self.assertIn('missions', families)
            self.assertIn('conversation', families)
        for name in ('X4LAN test offer', 'X4LAN test mission', 'X4LAN_Talk', 'X4LAN_UiMissions'):
            self.assertIn(name, MD)
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.FIXTURE_OFFER'), 'X4LAN test offer')


class CueReferenceTests(unittest.TestCase):
    def test_an_offer_travels_as_a_cue_and_resolves_on_every_client(self):
        calls = []
        for _ in (1, 2):
            lua, g = session(1)
            lua.execute("LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))")
            self.assertEqual(uirep.values(g.stock_calls), [])
            pushed = uirep.values(g.pushed)
            self.assertEqual(len(pushed), 1)
            op, hex_ = pushed[0][1], pushed[0][2]
            self.assertEqual(op, 0x47)
            self.assertIn('08' + '0000000000002329' + 'c0ffee01', hex_)     # tag cue_luaid, ID 9001, its check
            lua.execute(f"DUE={{[50]='1:71:{hex_}'}};S.apply(50)")
            calls.append(uirep.values(g.stock_calls))
        self.assertEqual(calls[0], calls[1])
        self.assertEqual(calls[0], ['SignalObject:100/accept/id:9001'])

    def test_every_players_pc_may_answer_the_question(self):
        # Without missions per player slot 2 sends no mission call; its PC's answer to slot 1's question is none and runs.
        lua, g = session(1)
        lua.execute("ran={};gate.ui_missions_run=function(slot,hex) ran[#ran+1]=slot..':'..hex;return 1,'Have(1)=1' end")
        lua.execute("DUE={[50]='2:72:07010101'};S.apply(50)")
        self.assertEqual(uirep.values(g.ran), ['2:07010101'])
        lua.execute("DUE={[51]='2:72:02'..string.rep('0',24)};S.apply(51)")
        self.assertEqual(len(uirep.values(g.ran)), 1)

    def test_a_call_that_names_an_offer_leaves_by_the_question(self):
        # Dynamic sector loading (24 Dec, p1gate-3-01): an offer can be on one PC alone, so the native half asks the others
        # before such a call goes out. It learns from the third argument which offer the call names; a call that names
        # none goes the usual way.
        lua, g = session(1)
        lua.execute('''
          named={};plain={}
          gate.ui_missions_push=function(op,hex,ref) named[#named+1]=op..':'..tostring(ref);return 1 end
          gate.ui_replay_push=function(op) plain[#plain+1]=op;return 1 end
          LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))
          env.SignalObject(make_id('100'),'x4lan_other')''')
        self.assertEqual(uirep.values(g.named), ['71:' + '0000000000002329' + 'c0ffee01'])
        self.assertEqual(uirep.values(g.plain), [0x47])
        self.assertEqual(g.S.captured, 2)

    def test_an_accept_signals_the_person_of_each_pcs_own_offer(self):
        # Dynamic sector loading (24 Dec, p1fgate-ma-01): both PCs had the offer, but its person is made by the offer's cue
        # on each PC under another ID: the clicking PC signalled it, the other found nobody ('gone'), and the mission was on
        # one PC alone. The person stays out of the event; the offer that was asked about names it on every PC.
        apart = 'gate.split_attention_state=function() return 2,7 end'
        details = ("env.GetMissionOfferDetails=function(id) local d={n=22};d[22]=ids[id]=='9001' and make_id(PERSON) or nil;"
                   "return unpack(d,1,22) end")
        lua, g = session(1)
        lua.execute(apart)
        lua.execute("""
          asked={};gate.ui_missions_push=function(op,hex,ref) asked[#asked+1]=ref;sent=hex;return 1 end
          LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))""")
        self.assertEqual(uirep.values(g.asked), ['0000000000002329c0ffee01'])
        self.assertIn('0000000000002329c0ffee01', g.sent)                        # the offer that was asked about, and
        self.assertNotIn(g.gate.ui_replay_ref('100'), g.sent)                    # not the person's ID on this PC
        for client, person in ((1, '100'), (2, '200')):
            lua2, g2 = session(client)
            g2.PERSON = person
            lua2.execute(apart + ';' + details)
            lua2.execute(f"DUE={{[50]='1:71:{g.sent}'}};S.apply(50)")
            self.assertEqual(uirep.values(g2.stock_calls), [f'SignalObject:{person}/accept/id:9001'])
            self.assertIsNone(g2.FAILED)
            # the question before it (kind 10): this PC says whether its offer has a person, too
            lua2.execute("""persons={};gate.ui_missions_run=function(slot,hex,person) persons[#persons+1]=person;return 1,'Ask' end
              DUE={[60]='1:72:0a010000000000002329c0ffee01',[61]='1:72:06020000000000002329c0ffee01'};S.apply(60);S.apply(61)""")
            self.assertEqual(uirep.values(g2.persons), [1, 0])
        # sectors with owners (X4MP_SECTOR_OWNER=far), sector loading off: the same way; without owners the person travels
        for row, asks in ((' far=1', 1), ('', 0)):
            lua3, g3 = session(1)
            lua3.execute("gate.split_attention_state=function() return 0,0 end;"
                         f"gate.own_snap=function(op) return op==23 and 'role=whole tick=1 whole=1 joins={row}' or nil end")
            lua3.execute("""gate.ui_missions_push=function(op,hex,ref) sent=hex;return 1 end
              LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))""")
            self.assertEqual(g3.gate.ui_replay_ref('100') not in g3.sent, bool(asks))
        # nobody behind this PC's offer: nothing runs, nothing stops, and its answer is no
        lua2.execute(f"env.GetMissionOfferDetails=function() return nil end;DUE={{[51]='1:71:{g.sent}'}};S.apply(51)")
        self.assertEqual(len(uirep.values(g2.stock_calls)), 1)
        lua2.execute("DUE={[62]='1:72:0a030000000000002329c0ffee01'};S.apply(62)")
        self.assertEqual(uirep.values(g2.persons), [1, 0, 0])
        self.assertIsNone(g2.FAILED)

    def test_an_accept_of_another_players_offer_is_refused_on_every_client(self):
        # Personal missions: offer 9001 is slot 2's (its generation made it), 9002 nobody's. Slot 3's accept of 9001 (a
        # stale or scripted menu; live r1b 4 Dec, the test op took slot 2's offer) is refused before any scope or call on
        # every client; slot 2's own accept and slot 3's accept of nobody's offer claim as before; slots 1 and 8 alike.
        mpp = r'''
          OWNERS={['9001']=2}
          mpp_calls={}
          gate.mpp_owner=function(text) return OWNERS[text] or 0 end
          gate.mpp_claim=function(k,id) mpp_calls[#mpp_calls+1]='claim:'..k..':'..id;OWNERS[id]=k;return 1 end
          gate.mpp_scope=function(k) mpp_calls[#mpp_calls+1]='scope:'..k;return 1 end
          gate.mpp_unscope=function(k) mpp_calls[#mpp_calls+1]='unscope:'..k;return 1 end
          gate.ui_replay_bypass=function() end
        '''

        def accept(own, offer):
            lua, g = session(own, extra='{mpp=true}')
            lua.execute(mpp)
            lua.execute(f"LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('{offer}'))")
            return lua, g, uirep.values(g.pushed)[0][2]

        for client in (1, 2, 3):
            lua, g, hex_ = accept(3, 9001)
            lua2, g2, own_hex = accept(2, 9001)
            lua.execute(f"DUE={{[50]='3:71:{hex_}',[51]='2:71:{own_hex}',[52]='8:71:{hex_}',[53]='1:71:{hex_}'}}")
            for tick in (50, 51, 52, 53):
                lua.execute(f'S.apply({tick})')
            logs = [line for line in uirep.values(g.logs) if 'UI_REPLAY_APPLIED' in line]
            self.assertIn('result=refused what=offer_of_slot_2 SignalObject(', logs[0])
            self.assertIn('result=applied what=SignalObject(', logs[1])
            self.assertIn('claim=true', logs[1])
            self.assertIn('result=refused what=offer_of_slot_2', logs[2])
            self.assertIn('result=refused what=offer_of_slot_2', logs[3])
            self.assertEqual(uirep.values(g.mpp_calls), ['claim:2:9001', 'scope:2', 'unscope:2'])
            self.assertEqual(uirep.values(g.stock_calls), ['SignalObject:100/accept/id:9001'])   # slot 2's own accept only
            self.assertEqual(lua.eval('S.offers_refused'), 3)
        # nobody's offer: anyone may take it, and from then on it is that player's
        lua, g, hex_ = accept(3, 9002)
        lua.execute(f"DUE={{[50]='3:71:{hex_}',[51]='2:71:{hex_}'}};S.apply(50);S.apply(51)")
        logs = [line for line in uirep.values(g.logs) if 'UI_REPLAY_APPLIED' in line]
        self.assertIn('result=applied', logs[0])
        self.assertIn('result=refused what=offer_of_slot_3', logs[1])
        # without missions per player nothing is refused (slot 1's capture; slots 2+ capture only with it)
        lua, g = session(1)
        lua.execute(mpp)
        lua.execute("LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))")
        hex_ = uirep.values(g.pushed)[0][2]
        lua.execute(f"DUE={{[50]='1:71:{hex_}'}};S.apply(50)")
        self.assertIn('result=applied', [line for line in uirep.values(g.logs) if 'UI_REPLAY_APPLIED' in line][0])

    def test_a_64_bit_mission_id_is_a_cue_too_gone_and_mismatch(self):
        lua, g = session(1)
        lua.execute('''
          ctx=S.ctx
          h=X4LAN_UI_REPLAY_CORE.encode_call({9001ULL},1,ctx)
          args,n=X4LAN_UI_REPLAY_CORE.decode_call(h,ctx)
          first=tostring(args[1])
        ''')
        self.assertTrue(g.h.startswith('01' + '09'))   # tag cue_id
        self.assertEqual(g.first, '9001ULL')
        lua.execute("CUES['9001']=nil;args,why=X4LAN_UI_REPLAY_CORE.decode_call(h,ctx)")
        self.assertIsNone(g.args)
        self.assertEqual(g.why, 'gone')
        lua.execute("CUES['9001']='deadbeef';args,why=X4LAN_UI_REPLAY_CORE.decode_call(h,ctx)")
        self.assertEqual(g.why, 'mismatch')
        self.assertEqual(g.FAILED, 'ui_ref_mismatch')

    def test_without_the_families_a_cue_stays_unmapped(self):
        lua, g = session(1, mask=256)
        lua.execute("LOCAL=1;env.SignalObject(make_id('100'),'accept',make_id('9001'))")
        self.assertEqual(uirep.values(g.pushed), [])
        self.assertTrue(any('UI_REPLAY_REFUSED what=SignalObject why=unmapped args=accept' in l for l in uirep.values(g.logs)))


class ConversationTests(unittest.TestCase):
    def test_slot_1_captures_and_every_client_makes_the_same_stock_call(self):
        calls = []
        for _ in (1, 2):
            lua, g = session(1)
            lua.execute("LOCAL=1;env.StartConversationFromMenu('X4LAN_Talk',make_id('100'),{1,2});env.SelectDialogOption(2);env.CancelConversation()")
            self.assertEqual(uirep.values(g.stock_calls), [])
            pushed = uirep.values(g.pushed)
            self.assertEqual([p[1] for p in pushed], [0x49, 0x49, 0x49])
            self.assertEqual([p[2][:2] for p in pushed], ['01', '07', '05'])
            self.assertEqual(pushed[1][2], '07' + '01' + '03' + double_hex(2.0))
            self.assertEqual(pushed[2][2], '05' + '00')
            due = ';'.join('1:73:' + p[2] for p in pushed)
            lua.execute(f"DUE={{[50]='{due}'}};S.apply(50)")
            calls.append(uirep.values(g.stock_calls))
            self.assertEqual(uirep.values(g.results), ['50:1', '50:1', '50:1'])
            logs = uirep.values(g.logs)
            self.assertTrue(any('UI_MISSIONS_CAPTURED' in l and 'what=SelectDialogOption via=lua' in l for l in logs))
            self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=1 op=73 result=applied what=SelectDialogOption(2)' in l for l in logs))
        self.assertEqual(calls[0], calls[1])
        # The start through MD on every client (X4 ignores a bare StartConversationFromMenu outside a closing menu: m1d, m1e).
        self.assertEqual(calls[0], ['AddUITriggeredEvent:X4LAN_UiConversation/Start/X4LAN_Talk,id:100,{1/2}', 'SelectDialogOption:2',
                                    'CancelConversation:'])

    def test_the_native_capture_decodes_as_the_lua_one(self):
        # players/missions/ui_missions.h uimis_guard: index 7, count 1, tag number, the double's bytes; index 5/6/8 with count 0.
        lua, g = session(2)        # any client applies slot 1's
        hex_ = '07' + '01' + '03' + double_hex(3.0)
        lua.execute(f"DUE={{[60]='1:73:{hex_};1:73:0800'}};S.apply(60)")
        self.assertEqual(uirep.values(g.stock_calls), ['SelectDialogOption:3', 'SelectBackOption:'])

    def test_the_answer_to_a_ships_question_is_raised_by_the_notifications_sequence(self):
        # players/missions/ui_missions.h UIMIS_C_ANSWER: number 17, count 1, tag number, the sequence's double; every client asks
        # the gate to raise the event for its own interaction ID of that notification (presentation/ui/menus/md_media.h mdv_answer)
        event = '11' + '01' + '03' + double_hex(4.0)
        for slot in (1, 2):
            lua, g = session(slot)
            lua.execute(f"RAISED={{}};gate.md_media_answer=function(seq) RAISED[#RAISED+1]=seq;return seq==4 and 1 or 0 end;DUE={{[50]='1:73:{event}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.RAISED), [4])
            self.assertEqual(uirep.values(g.stock_calls), [])
            self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=1 op=73 result=applied what=answer(4)' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
            self.assertIsNone(g.FAILED)
        # a question that is over is gone on every client alike; a section of slot 2 holding an answer stops
        lua, g = session(2)
        gone = '11' + '01' + '03' + double_hex(7.0)
        lua.execute(f"gate.md_media_answer=function(seq) return 0 end;DUE={{[50]='1:73:{gone}'}};S.apply(50)")
        self.assertTrue(any('op=73 result=refused what=gone' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
        self.assertIsNone(g.FAILED)
        lua.execute(f"DUE={{[51]='2:73:{event}'}};S.apply(51)")
        self.assertEqual(g.FAILED, 'ui_lua_op')
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.ANSWER'), 0x11)

    def test_slots_2_and_up_are_refused_with_an_info_line_at_most_every_90_ticks(self):
        lua, g = session(2)
        lua.execute("LOCAL=1;S.tick=100;env.StartConversationFromMenu('default',make_id('100'));env.SelectDialogOption(1)")
        lua.execute("S.tick=150;env.ProceedFromMenu('x');S.tick=190;env.ReturnFromMenu()")
        self.assertEqual(uirep.values(g.stock_calls), [])
        self.assertEqual(uirep.values(g.pushed), [])
        logs = uirep.values(g.logs)
        for name in ('StartConversationFromMenu', 'SelectDialogOption', 'ProceedFromMenu', 'ReturnFromMenu'):
            self.assertIn(f'UI_REPLAY_REFUSED what={name} why=slot', logs)
        self.assertEqual(uirep.values(g.notices), ['100:Multiplayer: StartConversationFromMenu works for player 1 only for now - nothing happened.',
                                                   '190:Multiplayer: ReturnFromMenu works for player 1 only for now - nothing happened.'])
        # A section of slot 2 holding one stops (the gate refuses it natively too).
        lua.execute("DUE={[50]='2:73:0500'};S.apply(50)")
        self.assertEqual(g.FAILED, 'ui_lua_op')

    # A conversation's owner slot (presentation/ui/replay/conversation_owner.h; the session's conv_slots).
    OWNER = r"""
      owner_calls={};OWNER_TAKE=1;OWNER_MAY=1
      gate.conversation_owner_take=function(k) owner_calls[#owner_calls+1]='take:'..k;return OWNER_TAKE end
      gate.conversation_owner_may=function(k) owner_calls[#owner_calls+1]='may:'..k;return OWNER_MAY end
      gate.mpp_scope=function(k) stock_calls[#stock_calls+1]='scope:'..k;return 1 end
      gate.mpp_unscope=function(k) stock_calls[#stock_calls+1]='unscope:'..k;return 1 end
      gate.mpp_generate=function(k) stock_calls[#stock_calls+1]='generate:'..k;return 1 end
    """

    def owner_session(self, slot):
        lua, g = uirep.client()
        lua.execute(MOCK)
        lua.execute(self.OWNER)
        lua.execute(f"missions_session({slot},{MASK},{{mpp=true,conv_slots=true,galaxy=function() return make_id('777') end}})")
        return lua, g

    def test_with_owners_any_slot_starts_and_only_the_owner_answers(self):
        lua, g = self.owner_session(2)
        lua.execute("LOCAL=1;S.tick=100;env.StartConversationFromMenu('X4LAN_Talk',make_id('100'))")
        self.assertEqual([p[2][:2] for p in uirep.values(g.pushed)], ['01'])          # a start: captured, the owner is not asked
        self.assertEqual(uirep.values(g.owner_calls), [])
        lua.execute("OWNER_MAY=0;env.SelectDialogOption(1)")                           # somebody else's conversation
        self.assertEqual(len(uirep.values(g.pushed)), 1)
        self.assertEqual(uirep.values(g.owner_calls), ['may:2'])
        self.assertIn('UI_REPLAY_REFUSED what=SelectDialogOption why=slot', uirep.values(g.logs))
        self.assertEqual(uirep.values(g.notices), ['100:Multiplayer: another player is in a conversation - nothing happened.'])
        lua.execute("OWNER_MAY=1;env.SelectDialogOption(2);env.CancelConversation()")   # its own
        self.assertEqual([p[2][:2] for p in uirep.values(g.pushed)], ['01', '07', '05'])
        self.assertEqual(uirep.values(g.stock_calls), [])                              # nothing ran on the capturing client

    def test_a_dead_player_begins_no_talk_and_takes_no_offer(self):
        for dead in (0, 1):
            lua, g = self.owner_session(2)
            lua.execute(f'''
              gate.pilot_slot_dead=function(k) return k==2 and {dead} or 0 end
              LOCAL=1;S.tick=40;env.StartConversationFromMenu('X4LAN_Talk',make_id('100'));env.CancelConversation()
              env.SignalObject(make_id('100'),'accept',make_id('200'));env.SignalObject(make_id('100'),'other')
              LOCAL=0;local due={{}};for _,e in ipairs(pushed) do due[#due+1]='2:'..e[1]..':'..e[2] end
              DUE={{[50]=table.concat(due,';')}};S.apply(50)''')
            rows = [l.split(' result=')[1] for l in uirep.values(g.logs) if l.startswith('UI_REPLAY_APPLIED')]
            self.assertEqual(len(rows), 4)
            refused = [r for r in rows if r.endswith(':dead')]
            want = ['refused what=StartConversationFromMenu:dead', 'refused what=SignalObject accept:dead'] if dead else []
            self.assertEqual(refused, want)
            self.assertIsNone(g.FAILED)
            self.assertEqual('take:2' in uirep.values(g.owner_calls), not dead)

    def test_a_dead_players_click_that_cannot_be_read_is_refused_and_the_replay_goes_on(self):
        # its object is gone (nil, 'gone'), or reading it raises: as every player's, and never an error out of the replay
        for reads, want in (("return nil,'gone'", 'refused what=gone'), ("error('gone here')", 'refused what=error')):
            lua, g = self.owner_session(2)
            lua.execute(f'''
              gate.pilot_slot_dead=function() return 1 end
              LOCAL=1;S.tick=40;env.SignalObject(make_id('100'),'accept',make_id('200'));LOCAL=0
              gate.ui_replay_resolve=function() {reads} end
              DUE={{[50]='2:'..pushed[1][1]..':'..pushed[1][2]..';2:73:0500'}};S.apply(50)''')
            rows = [l.split(' result=')[1] for l in uirep.values(g.logs) if l.startswith('UI_REPLAY_APPLIED')]
            self.assertEqual((rows[0], len(rows), g.FAILED), (want, 2, None))
            self.assertEqual(uirep.values(g.results)[0], '50:0')        # in the receipt, as every refused click
            self.assertEqual(len(uirep.values(g.results)), 2)

    def test_a_talk_names_its_person_and_begins_elsewhere_alone(self):
        # dynamic sector loading: a start is asked first, with the person it names (ui_missions asks_run); nothing else names one
        lua, g = self.owner_session(2)
        lua.execute("""
          named={};gate.ui_missions_push=function(op,hex,ref) named[#named+1]=hex:sub(1,2)..':'..tostring(ref);return 1 end
          LOCAL=1;S.tick=100;env.StartConversationFromMenu('default',make_id('100'),make_id('200'));env.SelectDialogOption(2)""")
        self.assertEqual(uirep.values(g.named), ['01:' + g.gate.ui_replay_ref('100'), '07:nil'])
        # a PC that does not have the person: every PC was told (take answers 1), so another object under the ID is no fault
        for why, told, failed in (('gone', 0, None), ('mismatch', 1, None), ('mismatch', 0, 'ui_ref_mismatch')):
            lua, g = self.owner_session(1)
            lua.execute("""
              LOCAL=1;S.tick=40;env.StartConversationFromMenu('default',make_id('100'))
              gate.ui_replay_resolve=function() return nil,WHY end
              gate.conversation_owner_take=function(k,a) owner_calls[#owner_calls+1]='take:'..k..':'..tostring(a);return TOLD end
            """, )
            g.WHY, g.TOLD = why, told
            event = uirep.values(g.pushed)[0][2]
            lua.execute(f"DUE={{[50]='2:73:{event}'}};S.apply(50)")
            self.assertEqual((uirep.values(g.owner_calls), g.FAILED), (['take:2:2'], failed))

    # The calls X4's menu helper makes when a menu closes (helper.lua closeMenu: UnsuspendConversation before every result;
    # CancelConversation or ReturnFromMenu from a menu opened while anybody talked). 6 Dec, the user's game: player 2's
    # Comm showed "another player is in a conversation" each time, and then worked.
    OTHER = 'Multiplayer: another player is in a conversation - nothing happened.'
    RUNNING = 'Multiplayer: another conversation is running - nothing happened.'

    def status_session(self, slot, owner, manager='1.0'):
        """gate.conversation_owner_status as presentation/ui/replay/conversation_owner.h writes it, and may / take by its rules."""
        lua, g = self.owner_session(slot)
        lua.execute(r"""
          CONV_OWNER,CONV_MANAGER=%d,'%s'
          gate.conversation_owner_status=function() return 'armed=1 why=- owner='..CONV_OWNER..' since=0 left_idle=0 manager='..CONV_MANAGER..' taken=0 busy=0 refused=0' end
          gate.conversation_owner_may=function(k) owner_calls[#owner_calls+1]='may:'..k
            if CONV_OWNER~=0 then return CONV_OWNER==k and 1 or 0 end
            return k==1 and 1 or 0 end
          gate.conversation_owner_take=function(k) owner_calls[#owner_calls+1]='take:'..k;return CONV_OWNER==0 and CONV_MANAGER=='1.0' and 1 or 0 end
          LOCAL=1;S.tick=100
        """ % (owner, manager))
        return lua, g

    def refusals(self, g):
        return [l for l in uirep.values(g.logs) if l.startswith('UI_REPLAY_REFUSED')]

    def test_a_comm_of_player_k_is_silent_and_captured(self):
        for slot in (2, 3, 8):
            lua, g = self.status_session(slot, 0)
            before = lua.eval('S.refused')
            lua.execute("env.UnsuspendConversation();env.StartConversationFromMenu('default',make_id('100'),make_id('200'))")   # the helper's order
            self.assertEqual([p[2][:2] for p in uirep.values(g.pushed)], ['01'])
            self.assertEqual((uirep.values(g.notices), self.refusals(g), uirep.values(g.owner_calls)), ([], [], []))   # not counted as refused either
            self.assertEqual((lua.eval('S.refused'), lua.eval('S.conv_routine')), (before, 1))
            self.assertEqual(uirep.values(g.stock_calls), [])           # the manager is simulation: never run on one client

    def test_the_owners_calls_are_captured_and_replayed_in_its_scope(self):
        for slot in (2, 3, 8):
            lua, g = self.status_session(slot, slot, '4.1')
            lua.execute('env.UnsuspendConversation();env.ReturnFromMenu();env.UnsuspendConversation();env.CancelConversation()')
            pushed = uirep.values(g.pushed)
            self.assertEqual([p[2] for p in pushed], ['0600', '0400', '0600', '0500'])
            self.assertEqual((uirep.values(g.notices), self.refusals(g)), ([], []))
            lua.execute(f"LOCAL=0;DUE={{[110]='{slot}:73:0600;{slot}:73:0400'}};S.apply(110)")
            self.assertEqual(uirep.values(g.stock_calls), [f'scope:{slot}', 'UnsuspendConversation:', f'unscope:{slot}', f'scope:{slot}', 'ReturnFromMenu:', f'unscope:{slot}'])

    # The owner's DIALOG_SKIPLINE key (conversation_cancel.h cvc_dialog_key): number 18, no arguments; every client
    # runs X4's handler at the apply (gate.conversation_skipline), in the owner's scope; anybody else's is not applied.
    SKIP = "SKIP=1;gate.conversation_skipline=function() stock_calls[#stock_calls+1]='skipline';return SKIP end"

    def test_the_owners_skip_line_runs_on_every_client_in_its_scope(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.status_session(slot, slot, '4.1')
            lua.execute(self.SKIP)
            lua.execute(f"LOCAL=0;DUE={{[110]='{slot}:73:1200'}};S.apply(110)")
            want = ['skipline'] if slot == 1 else [f'scope:{slot}', 'skipline', f'unscope:{slot}']
            self.assertEqual(uirep.values(g.stock_calls), want)
            self.assertEqual(uirep.values(g.owner_calls), [f'may:{slot}'])
            self.assertIsNone(g.FAILED)
        lua, g = self.status_session(2, 2, '4.1')                               # the conversation over by then: the same everywhere
        lua.execute(self.SKIP + ";SKIP=0;LOCAL=0;DUE={[110]='2:73:1200'};S.apply(110)")
        self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'skipline', 'unscope:2'])
        self.assertIsNone(g.FAILED)

    def test_a_save_waits_on_at_every_click_of_the_talks_own_player(self):
        """S.talk_said (the probe's X4LAN_TALK.said) at the step the click runs on every client, whether X4 took the call or not;
        nobody else's click counts. A talk nobody owns is player 1's."""
        for slot, owner, want in ((1, 1, [110]), (2, 2, [110]), (8, 8, [110]), (1, 0, [110]), (2, 0, []), (1, 2, []), (2, 1, []), (3, 2, [])):
            for record in ('0400', '1200'):                                      # ReturnFromMenu; the skip-line key
                with self.subTest(slot=slot, owner=owner, record=record):
                    lua, g = self.status_session(slot, owner, '4.1')
                    lua.execute(self.SKIP + ';SAID={};S.talk_said=function(tick) SAID[#SAID+1]=tick end')
                    lua.execute(f"SKIP=0;LOCAL=0;DUE={{[110]='{slot}:73:{record}'}};S.apply(110)")
                    self.assertEqual(uirep.values(g.SAID), want)
                    self.assertIsNone(g.FAILED)

    def test_a_skip_line_of_another_player_is_not_applied(self):
        for slot, owner in ((1, 2), (2, 1), (3, 2)):
            lua, g = self.status_session(slot, owner, '4.1')
            lua.execute(self.SKIP)
            lua.execute(f"LOCAL=0;DUE={{[110]='{slot}:73:1200'}};S.apply(110)")
            self.assertEqual(uirep.values(g.stock_calls), [])
        lua, g = self.status_session(2, 2, '4.1')                               # a gate without the apply: the session stops
        lua.execute("gate.conversation_skipline=nil;LOCAL=0;DUE={[110]='2:73:1200'};S.apply(110)")
        self.assertEqual(g.FAILED, 'ui_lua_op')

    def test_player_1_is_as_before_with_nobody_talking(self):
        lua, g = self.status_session(1, 0)
        lua.execute('env.UnsuspendConversation();env.CancelConversation()')
        self.assertEqual([p[2] for p in uirep.values(g.pushed)], ['0600', '0500'])
        self.assertEqual((uirep.values(g.notices), self.refusals(g)), ([], []))

    def test_a_call_while_somebody_else_talks_is_heard_by_its_player_alone(self):
        for own, slot, owner, heard in ((2, 2, 1, 1), (1, 1, 2, 1), (2, 2, 0, 1), (3, 2, 1, 0), (2, 2, 2, 0), (1, 2, 1, 0)):
            with self.subTest(own=own, slot=slot, owner=owner):
                lua, g = self.status_session(own, 0)
                lua.execute("sounds={};env.PlaySound=function(name) sounds[#sounds+1]=name end;"
                            "env.StartConversationFromMenu('default',make_id('100'),make_id('200'))")
                [record] = [p[2] for p in uirep.values(g.pushed)]
                lua.execute(f"CONV_OWNER,CONV_MANAGER={owner},'3.1';LOCAL=0;S.tick=110;DUE={{[110]='{slot}:73:{record}'}};S.apply(110)")
                self.assertEqual(uirep.values(g.sounds), ['ui_target_set_fail'] * heard)
                rows = [l for l in uirep.values(g.logs) if l.startswith('UI_TALK_REFUSED')]
                self.assertEqual(rows, [f'UI_TALK_REFUSED tick=110 slot={slot} owner={owner} sound=true'] * heard)
                self.assertEqual(uirep.values(g.stock_calls), [])
                self.assertIsNone(g.FAILED)

    def test_closing_a_menu_while_another_player_talks_says_nothing(self):
        for slot, owner in ((1, 2), (2, 1), (3, 2), (8, 3)):
            lua, g = self.status_session(slot, owner, '4.1')
            lua.execute('env.UnsuspendConversation();env.CancelConversation();env.UnsuspendConversation();env.ReturnFromMenu()')
            self.assertEqual((uirep.values(g.pushed), uirep.values(g.notices), self.refusals(g), uirep.values(g.stock_calls)), ([], [], [], []))

    def test_an_answer_to_another_players_conversation_is_still_refused_aloud(self):
        for name, args in (('SelectDialogOption', '1'), ('SelectBackOption', ''), ('ProceedFromMenu', "'x'")):
            lua, g = self.status_session(2, 1, '4.1')
            lua.execute(f'env.{name}({args})')
            self.assertEqual((uirep.values(g.pushed), uirep.values(g.notices)), ([], ['100:' + self.OTHER]))
            self.assertEqual(self.refusals(g), [f'UI_REPLAY_REFUSED what={name} why=slot'])

    def test_a_scripts_conversation_is_refused_aloud_to_players_2_and_up(self):
        for slot in (2, 3, 8):                                          # nobody owns it and it runs: the player may have meant it
            lua, g = self.status_session(slot, 0, '4.1')
            lua.execute('env.UnsuspendConversation()')
            self.assertEqual(uirep.values(g.notices), [])
            lua.execute('env.CancelConversation()')
            self.assertEqual(uirep.values(g.notices), ['100:' + self.OTHER])
        lua, g = self.status_session(2, 0, '1.0')                       # nobody talks at all: as X4 for its own player
        lua.execute('env.CancelConversation();env.ReturnFromMenu()')
        self.assertEqual((uirep.values(g.notices), self.refusals(g)), ([], []))

    def test_without_the_status_the_calls_are_refused_as_before(self):
        lua, g = self.status_session(2, 1, '4.1')
        for broken in ('gate.conversation_owner_status=nil', "gate.conversation_owner_status=function() error('x') end", "gate.conversation_owner_status=function() return '' end"):
            lua.execute(broken + ';logs_at=#logs;env.UnsuspendConversation()')
            self.assertEqual(uirep.values(g.logs)[-1], 'UI_REPLAY_REFUSED what=UnsuspendConversation why=slot')

    def test_the_player_whose_start_found_the_conversation_taken_is_told(self):
        for slot in (1, 2, 3, 8):
            owner = 2 if slot != 2 else 1
            for client in (slot, 4):                                    # its own client, and somebody else's
                lua, g = self.status_session(client, owner, '4.1')
                start = '01' + self.start_hex(lua, "'default',make_id('100')")
                lua.execute(f"LOCAL=0;DUE={{[110]='{slot}:73:{start}'}};S.apply(110)")
                self.assertEqual(uirep.values(g.results)[-1], '110:0')
                self.assertEqual(uirep.values(g.notices), ['100:' + self.OTHER] if client == slot else [])
                self.assertIsNone(g.FAILED)
        for owner, text in ((3, []), (0, ['100:' + self.RUNNING])):     # its own already (a double click); a script's
            lua, g = self.status_session(3, owner, '4.1')
            start = '01' + self.start_hex(lua, "'default',make_id('100')")
            lua.execute(f"LOCAL=0;DUE={{[110]='3:73:{start}'}};S.apply(110)")
            self.assertEqual(uirep.values(g.notices), text)

    def test_slot_k_start_is_signalled_in_its_scope_with_the_generation_open(self):
        for client in (1, 2):
            lua, g = self.owner_session(client)
            start = '01' + self.start_hex(lua, "'X4LAN_Talk',make_id('100')")
            lua.execute(f"DUE={{[50]='2:73:{start}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.owner_calls), ['take:2'])
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'generate:2', 'SignalObject:777/x4lan_conversation:X4LAN_Talk/id:100',
                                                           'generate:0', 'unscope:2'])
            self.assertEqual(uirep.values(g.results), ['50:1'])
            # its choice: the owner's call in its scope; another slot's is refused the same everywhere
            lua.execute(f"stock_calls={{}};owner_calls={{}};DUE={{[60]='2:73:07' .. '01' .. '03' .. '{double_hex(2.0)}'}};S.apply(60)")
            self.assertEqual(uirep.values(g.owner_calls), ['may:2'])
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'SelectDialogOption:2', 'unscope:2'])
            lua.execute("stock_calls={};OWNER_MAY=0;DUE={[70]='1:73:0500'};S.apply(70)")
            self.assertEqual(uirep.values(g.stock_calls), [])
            self.assertEqual(uirep.values(g.results)[-1], '70:0')
            self.assertIsNone(g.FAILED)

    def test_slot_k_comm_on_a_ship_passes_the_ship_as_the_parameter(self):
        # The interact menu's Comm (buttonComm): 'default' with the pilot and the ship; slot k's start signals both (MD
        # ConversationStartSlot: start_conversation with convparam). Any other parameter, or one for another conversation,
        # is refused the same on every client.
        for client in (1, 2):
            lua, g = self.owner_session(client)
            start = '01' + self.start_hex(lua, "'default',make_id('100'),make_id('200')")
            lua.execute(f"DUE={{[50]='2:73:{start}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'generate:2',
                                                           'SignalObject:777/x4lan_conversation:default/id:100/id:200',
                                                           'generate:0', 'unscope:2'])
            self.assertEqual(uirep.values(g.results), ['50:1'])
            start = '01' + self.start_hex(lua, "'X4LAN_Talk',make_id('100'),make_id('200')")
            lua.execute(f"stock_calls={{}};DUE={{[60]='2:73:{start}'}};S.apply(60)")
            self.assertEqual(uirep.values(g.stock_calls), [])
            self.assertEqual(uirep.values(g.results)[-1], '60:0')
            # menu conversations gTrade_offerselect and gMain_propertyResult mirror ConversationStart for slot 2+
            for conv, tick in (('gTrade_offerselect', 70), ('gMain_propertyResult', 80)):
                start = '01' + self.start_hex(lua, f"'{conv}',make_id('100'),make_id('200')")
                lua.execute(f"stock_calls={{}};DUE={{[{tick}]='2:73:{start}'}};S.apply({tick})")
                self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'generate:2',
                                                               f'SignalObject:777/x4lan_conversation:{conv}/id:100/id:200',
                                                               'generate:0', 'unscope:2'])
                self.assertEqual(uirep.values(g.results)[-1], f'{tick}:1')
            # arbitrary unlisted conversation names stay refused
            start = '01' + self.start_hex(lua, "'unlisted_conv',make_id('100')")
            lua.execute(f"stock_calls={{}};DUE={{[90]='2:73:{start}'}};S.apply(90)")
            self.assertEqual(uirep.values(g.stock_calls), [])
            self.assertEqual(uirep.values(g.results)[-1], '90:0')
            self.assertIsNone(g.FAILED)

    def test_comm_in_flight_takes_the_menus_own_comm_button(self):
        # In flight the interact menu lists Comm as a player action (PerformCompSlotPlayerAction: the engine's comm, refused
        # by the guard for every slot). The family sends that one click to the menu's buttonComm (StartConversationFromMenu);
        # every other player action, and the replay itself, stay X4's.
        lua, g = self.owner_session(2)
        lua.execute(r"""
          CLICKS={}
          MENU={name='InteractMenu',
            buttonPerformPlayerAction=function(id,t) CLICKS[#CLICKS+1]='perform:'..tostring(id)..':'..tostring(t) end,
            buttonComm=function() CLICKS[#CLICKS+1]='comm' end}
          S=nil
          missions_session(2,%d,{mpp=true,conv_slots=true,galaxy=function() return make_id('777') end,menus=function() return {MENU} end})
          S.wrap_hire_menus();S.wrap_hire_menus()
          LOCAL=1;MENU.buttonPerformPlayerAction(4,'comm');MENU.buttonPerformPlayerAction(5,'lua;guidance')
          LOCAL=0;MENU.buttonPerformPlayerAction(6,'comm')
        """ % MASK)
        self.assertEqual(uirep.values(g.CLICKS), ['comm', 'perform:5:lua;guidance', 'perform:6:comm'])
        logs = uirep.values(g.logs)
        self.assertEqual(sum('UI_MISSIONS_COMM_SCOPE menu=InteractMenu' in l for l in logs), 1)
        self.assertTrue(any('UI_MISSIONS_COMM tick=' in l and 'via=buttonComm' in l for l in logs))

    def test_with_owners_any_slot_answers_a_ships_question_and_takes_the_conversation(self):
        # The answer starts the conversation the ship's script holds next: it takes the conversation for its slot first,
        # as a start does; a conversation already running refuses it on every client alike, nothing raised.
        event = '11' + '01' + '03' + double_hex(4.0)
        for client in (1, 2):
            lua, g = self.owner_session(client)
            # the answering slot goes with the sequence: slot k's answer is raised in slot k's scope (mdv_answer_as)
            lua.execute(f"RAISED={{}};AS={{}};gate.md_media_answer=function(seq,slot) RAISED[#RAISED+1]=seq;AS[#AS+1]=slot;return 1 end;DUE={{[50]='2:73:{event}'}};S.apply(50)")
            self.assertEqual((uirep.values(g.owner_calls), uirep.values(g.RAISED), uirep.values(g.AS)), (['take:2'], [4], [2]))
            self.assertTrue(any('slot=2 op=73 result=applied what=answer(4)' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
            lua.execute(f"owner_calls={{}};OWNER_TAKE=0;DUE={{[60]='1:73:{event}'}};S.apply(60)")
            self.assertEqual((uirep.values(g.owner_calls), uirep.values(g.RAISED)), (['take:1'], [4]))
            self.assertTrue(any('slot=1 op=73 result=refused what=busy' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
            # refused because somebody talks: the question stays on that player's monitor, and their key answers it again
            lua.execute(f"X4LAN_CHAT={{answered=7}};DUE={{[70]='2:73:{event}'}};S.apply(70)")
            self.assertEqual(lua.eval('X4LAN_CHAT.answered'), None if client == 2 else 7)
            self.assertIsNone(g.FAILED)

    def test_an_answer_takes_the_callers_offer_as_the_boards_accept_does(self):
        # live H1 (11 Dec): md.Story_Hyperion's call is the Huntress' offer; the board's accept claims the offer for its slot
        # first, the answer took nothing and the mission would have run as nobody's. After a raised answer the offer whose
        # person the question is about (GetMissionOfferDetails' 22nd answer) and that nobody owns is claimed for the
        # answering slot; one of the slot's own stays, another player's is not taken, no person or no raise: nothing.
        event = '11' + '01' + '03' + double_hex(4.0)
        for client in (1, 2):
            lua, g = uirep.client()
            lua.execute(MOCK)
            lua.execute(self.OWNER)
            lua.execute(r"""
              OWNERS={};CLAIMS={};ACTOR=make_id('555');OTHER=make_id('556');RAISE=1;WHO='555'
              gate.mpp_owner=function(d) return OWNERS[d] or 0 end
              gate.mpp_claim=function(k,d) CLAIMS[#CLAIMS+1]=k..':'..d;OWNERS[d]=k;return 1 end
              gate.md_media_actor=function(seq) return WHO end
              gate.md_media_answer=function(seq,slot) return RAISE end
              C=C or {}
              C.GetNumCurrentMissionOffers=function(board) return board and 2 or 0 end
              C.GetCurrentMissionOffers=function(list,n,board) list[0]=9100;list[1]=9101;return 2 end
              env.ConvertStringToLuaID=function(s) return s end
              env.GetMissionOfferDetails=function(id) local t={};t[1]='offer '..id;t[22]=(id=='9101' and ACTOR or OTHER);return unpack(t,1,22) end
            """)
            lua.execute(f"missions_session({client},{MASK},{{mpp=true,conv_slots=true,galaxy=function() return make_id('777') end}})")
            lua.execute(f"DUE={{[50]='2:73:{event}'}};S.apply(50)")
            logs = uirep.values(g.logs)
            self.assertTrue(any('slot=2 op=73 result=applied what=answer(4) offer=9101:claimed' in l for l in logs), logs[-3:])
            self.assertEqual(uirep.values(g.CLAIMS), ['2:9101'])
            lua.execute(f"OWNER_TAKE=1;DUE={{[60]='2:73:{event}'}};S.apply(60)")                     # the slot's own already
            self.assertTrue(any('what=answer(4) offer=9101:own' in l for l in uirep.values(g.logs)))
            lua.execute(f"DUE={{[70]='3:73:{event}'}};S.apply(70)")                                  # player 2's: not player 3's to take
            self.assertTrue(any('slot=3 op=73 result=applied what=answer(4) offer=9101:slot2' in l for l in uirep.values(g.logs)))
            lua.execute(f"WHO='999';DUE={{[80]='3:73:{event}'}};S.apply(80)")                       # nobody's offer of that person
            self.assertTrue(any(l.endswith('slot=3 op=73 result=applied what=answer(4)') or 'what=answer(4)' in l and 'offer=' not in l
                                for l in uirep.values(g.logs)[-2:]), uirep.values(g.logs)[-2:])
            lua.execute(f"WHO='555';RAISE=0;OWNERS={{}};DUE={{[90]='3:73:{event}'}};S.apply(90)")    # not raised: nothing taken
            self.assertEqual(uirep.values(g.CLAIMS), ['2:9101'])
            self.assertIsNone(g.FAILED)

    def test_an_answer_scans_offers_inside_the_answering_slots_scope(self):
        # Offer discovery filters GetCurrentMissionOffers by the active universe player (P_1 when unscoped), so
        # player 2 answering an offer-actor call in another sector only sees the offer inside mpp_scope(2).
        event = '11' + '01' + '03' + double_hex(4.0)
        for client in (1, 2):
            lua, g = uirep.client()
            lua.execute(MOCK)
            lua.execute(self.OWNER)
            lua.execute(r"""
              OWNERS={};CLAIMS={};SCOPE=0;ACTOR=make_id('555');WHO='555'
              gate.mpp_owner=function(d) return OWNERS[d] or 0 end
              gate.mpp_claim=function(k,d) CLAIMS[#CLAIMS+1]=k..':'..d;OWNERS[d]=k;return 1 end
              gate.mpp_scope=function(k) SCOPE=k;stock_calls[#stock_calls+1]='scope:'..k;return 1 end
              gate.mpp_unscope=function(k) SCOPE=0;stock_calls[#stock_calls+1]='unscope:'..k;return 1 end
              gate.md_media_actor=function(seq) return WHO end
              gate.md_media_answer=function(seq,slot) return 1 end
              C=C or {}
              C.GetNumCurrentMissionOffers=function(board) return (board and SCOPE==2) and 1 or 0 end
              C.GetCurrentMissionOffers=function(list,n,board) if SCOPE==2 then list[0]=9101;return 1 end return 0 end
              env.ConvertStringToLuaID=function(s) return s end
              env.GetMissionOfferDetails=function(id) local t={};t[1]='offer '..id;t[22]=ACTOR;return unpack(t,1,22) end
            """)
            lua.execute(f"missions_session({client},{MASK},{{mpp=true,conv_slots=true,galaxy=function() return make_id('777') end}})")
            lua.execute(f"DUE={{[50]='2:73:{event}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.CLAIMS), ['2:9101'])
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'unscope:2'])
            self.assertEqual(g.SCOPE, 0)
            self.assertTrue(any('slot=2 op=73 result=applied what=answer(4) offer=9101:claimed' in l for l in uirep.values(g.logs)))
            # slot 1 stays unscoped (canonical player)
            lua.execute(f"stock_calls={{}};OWNERS={{}};DUE={{[60]='1:73:{event}'}};S.apply(60)")
            self.assertEqual(uirep.values(g.stock_calls), [])
            self.assertIsNone(g.FAILED)

    def test_with_owners_the_answer_carries_its_slot_for_slots_1_3_and_8_and_a_refused_scope_raises_nothing(self):
        # live H1 (11 Dec): player 2's Hyperion answer was raised outside its scope, on player 1's object; the slot rides
        # every answer now, and a scope the gate cannot open (-1) is 'mpp_scope' on every client, not a failed session
        event = '11' + '01' + '03' + double_hex(4.0)
        for client in (1, 2):
            lua, g = self.owner_session(client)
            lua.execute("RAISED={};AS={};gate.md_media_answer=function(seq,slot) RAISED[#RAISED+1]=seq;AS[#AS+1]=slot;return 1 end")
            for tick, slot in ((50, 1), (60, 3), (70, 8)):
                lua.execute(f"OWNER_TAKE=1;DUE={{[{tick}]='{slot}:73:{event}'}};S.apply({tick})")
                self.assertTrue(any(f'slot={slot} op=73 result=applied what=answer(4)' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
            self.assertEqual(uirep.values(g.AS), [1, 3, 8])
            lua.execute(f"gate.md_media_answer=function(seq,slot) return -1 end;OWNER_TAKE=1;DUE={{[80]='3:73:{event}'}};S.apply(80)")
            self.assertTrue(any('slot=3 op=73 result=refused what=mpp_scope' in l for l in uirep.values(g.logs)), uirep.values(g.logs)[-3:])
            self.assertIsNone(g.FAILED)

    def test_an_ai_dock_signal_of_slot_k_runs_in_its_scope_with_the_generation_open(self):
        # core K.SLOT_SIGNALS (the debug ops ai_dock / ai_dock_station; MD AiDock): as the slot's conversation start, so
        # the cue instance is slot k's and dock_player_ship_at docks slot k's ship; slot 1's: as any of its signals
        for client in (1, 2):
            lua, g = self.owner_session(client)
            lua.execute("LOCAL=1;pushed={};env.SignalObject(make_id('200'),'x4lan_ai_dock',make_id('100'));LOCAL=0")
            pushed = uirep.values(g.pushed)
            self.assertEqual((len(pushed), pushed[0][1]), (1, 0x47))
            self.assertEqual(uirep.values(g.stock_calls), [])                 # nothing ran on the capturing client
            lua.execute(f"DUE={{[50]='2:71:{pushed[0][2]}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'generate:2', 'SignalObject:200/x4lan_ai_dock/id:100', 'generate:0', 'unscope:2'])
            lua.execute(f"stock_calls={{}};DUE={{[60]='1:71:{pushed[0][2]}'}};S.apply(60)")
            self.assertEqual(uirep.values(g.stock_calls), ['SignalObject:200/x4lan_ai_dock/id:100'])
            # another signal of slot 2: its scope, no generation
            lua.execute("LOCAL=1;pushed={};env.SignalObject(make_id('200'),'x4lan_avatar_hold',21);LOCAL=0")
            lua.execute(f"stock_calls={{}};DUE={{[70]='2:71:{uirep.values(g.pushed)[0][2]}'}};S.apply(70)")
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'SignalObject:200/x4lan_avatar_hold/21', 'unscope:2'])
            self.assertIsNone(g.FAILED)

    def test_a_wing_key_goes_out_with_the_pressers_own_target_as_that_slots_signal(self):
        # players/input/pilot_stock, 24 Dec: X4's script for the two wing keys hears slot 1's player only (core S.wing_key,
        # MD WingKey); the gate hands the key over with the comm key's person (gate.ui_compslot_talk's second value)
        for client in (1, 2):
            lua, g = uirep.client()
            lua.execute(MOCK)
            lua.execute(self.OWNER)
            lua.execute("MARK=function(on) MARKS[#MARKS+1]=on;LOCAL=on==0 and 1 or 0 end")
            lua.execute(f"missions_session({client},{MASK},{{mpp=true,conv_slots=true,local_mark=MARK,galaxy=function() return make_id('777') end}})")
            lua.execute("""
              local ffi=require('ffi')
              MARKS={};SOUNDS={};WING=0;SUBS={'one','two'};TARGET=make_id('100')
              gate.ui_compslot_talk=function() local w=WING;WING=0;return nil,w end
              gate.ui_replay_local=function() return LOCAL end
              ffi.C={GetPlayerControlledShipID=function() return SHIP or 300 end,GetPlayerGalaxyID=function() return 200 end}
              env.ConvertStringToLuaID=function(s) return make_id(s) end
              env.GetSubordinates=function() return SUBS end
              env.GetPlayerTarget=function() return TARGET end
              env.PlaySound=function(s) SOUNDS[#SOUNDS+1]=s end
              pushed={}
            """)
            lua.execute("S.talk_click(10)")
            self.assertEqual((uirep.values(g.pushed), uirep.values(g.MARKS)), ([], []))      # no key: nothing
            lua.execute("WING=1;S.talk_click(20)")
            pushed = uirep.values(g.pushed)
            self.assertEqual((len(pushed), pushed[0][1], uirep.values(g.MARKS)), (1, 0x47, [0, 1]))
            self.assertEqual(uirep.values(g.stock_calls), [])                 # nothing ran on the presser's client
            lua.execute(f"DUE={{[50]='2:71:{pushed[0][2]}'}};S.apply(50)")
            self.assertEqual(uirep.values(g.stock_calls), ['scope:2', 'generate:2', 'SignalObject:200/x4lan_wing_attack/id:100', 'generate:0', 'unscope:2'])
            lua.execute("pushed={};stock_calls={};TARGET=nil;WING=2;S.talk_click(60)")   # resume needs no target
            lua.execute(f"DUE={{[70]='2:71:{uirep.values(g.pushed)[0][2]}'}};S.apply(70)")
            self.assertTrue(any(c.startswith('SignalObject:200/x4lan_wing_resume') for c in uirep.values(g.stock_calls)), uirep.values(g.stock_calls))
            self.assertEqual(uirep.values(g.SOUNDS), [])
            # no target to attack, no ship that follows, no ship: X4's sound on this client, nothing sent
            lua.execute("pushed={};WING=1;S.talk_click(80);SUBS={};TARGET=make_id('100');WING=1;S.talk_click(90);SHIP=0;WING=2;S.talk_click(95)")
            self.assertEqual(uirep.values(g.pushed), [])
            self.assertEqual(uirep.values(g.SOUNDS), ['ui_interaction_not_possible'] * 3)
            rows = [l.split(' result=')[1] for l in uirep.values(g.logs) if l.startswith('UI_WING_KEY')]
            self.assertEqual(rows, ['asked_ships=2', 'asked_ships=2', 'no_target', 'no_wing', 'no_ship'])
            self.assertIsNone(g.FAILED)

    def start_hex(self, lua, call):
        lua.execute(f"LOCAL=1;pushed={{}};env.StartConversationFromMenu({call});LOCAL=0")
        return uirep.values(lua.globals().pushed)[0][2][2:]

    def test_the_scripts_hear_whose_conversation_it_is_in_that_players_scope(self):
        for client in (1, 2):
            lua, g = self.owner_session(client)
            lua.execute("TOLD={S.talk_of(2),S.talk_of(1),S.talk_of(0)}")
            self.assertEqual(uirep.values(g.TOLD), ['signalled'] * 3)
            self.assertEqual([c.split('/id:')[0] for c in uirep.values(g.stock_calls)],
                             ['scope:2', 'generate:2', 'SignalObject:777/x4lan_talk_of/2', 'generate:0', 'unscope:2',
                              'SignalObject:777/x4lan_talk_of/1', 'SignalObject:777/x4lan_talk_of/0'])
            self.assertEqual(uirep.values(g.pushed), [])   # nothing goes to the relay: every client says it itself
            self.assertIsNone(g.FAILED)

    def test_a_busy_manager_and_an_unknown_conversation_refuse_the_same_everywhere(self):
        lua, g = self.owner_session(1)
        start = '01' + self.start_hex(lua, "'X4LAN_Talk',make_id('100')")
        lua.execute(f"OWNER_TAKE=0;DUE={{[50]='2:73:{start}'}};S.apply(50)")
        self.assertEqual(uirep.values(g.stock_calls), [])
        self.assertEqual(uirep.values(g.results), ['50:0'])
        other = '01' + self.start_hex(lua, "'gUnknown_conversation',make_id('100')")
        lua.execute(f"OWNER_TAKE=1;DUE={{[60]='2:73:{other}'}};S.apply(60)")           # a conversation MD's slot cue does not know
        self.assertEqual(uirep.values(g.stock_calls), [])
        self.assertEqual(uirep.values(g.results)[-1], '60:0')
        # slot 1's start keeps its own path, and takes the conversation too
        lua.execute(f"owner_calls={{}};DUE={{[70]='1:73:{start}'}};S.apply(70)")
        self.assertEqual(uirep.values(g.owner_calls), ['take:1'])
        self.assertEqual(uirep.values(g.stock_calls), ['AddUITriggeredEvent:X4LAN_UiConversation/Start/X4LAN_Talk,id:100,nil'])
        self.assertIsNone(g.FAILED)

    def test_the_probe_the_simulation_and_the_apply_run_the_stock_function_at_once(self):
        lua, g = session(2)
        lua.execute("LOCAL=0;env.SelectDialogOption(1);LOCAL=1;S.replaying=true;env.CancelConversation();S.replaying=false")
        self.assertEqual(uirep.values(g.stock_calls), ['SelectDialogOption:1', 'CancelConversation:'])
        self.assertEqual(uirep.values(g.pushed), [])

    def test_what_does_not_encode_is_refused_and_a_native_refusal_is_named(self):
        lua, g = session(1)
        lua.execute("LOCAL=1;env.StartConversationFromMenu('default',make_id('777'))")
        self.assertEqual(uirep.values(g.pushed), [])
        self.assertIn('UI_REPLAY_REFUSED what=StartConversationFromMenu why=unmapped', uirep.values(g.logs))
        lua.execute("PUSH_RESULT=0;env.CancelConversation()")
        self.assertIn('UI_REPLAY_REFUSED what=CancelConversation why=native', uirep.values(g.logs))

    def test_a_missing_global_refuses_the_arming_and_off_leaves_them_alone(self):
        lua, g = uirep.client()
        lua.execute(MOCK + 'env.SelectBackOption=nil')
        with self.assertRaises(Exception) as caught:
            lua.execute(f'missions_session(1,{MASK})')
        self.assertIn('conversation family without the Lua global SelectBackOption', str(caught.exception))
        lua, g = uirep.client()
        lua.execute(MOCK + "before=env.SelectDialogOption;missions_session(1,256+2048);same=before==env.SelectDialogOption")
        self.assertTrue(g.same)


class MissionTests(unittest.TestCase):
    def test_mission_events_run_natively_on_every_client(self):
        for client in (1, 2):
            lua, g = session(client)
            lua.execute("RUN_WHAT='AbortMission(9001)';DUE={[50]='1:72:01'..string.rep('00',12)};S.apply(50)")
            self.assertEqual(uirep.values(g.mission_runs), ['1:01' + '00'*12])
            self.assertIn('UI_REPLAY_APPLIED tick=50 slot=1 op=72 result=applied what=AbortMission(9001)', uirep.values(g.logs))
            lua.execute("RUN_OK=0;RUN_WHAT='AbortMission:gone';DUE={[51]='1:72:01'};S.apply(51)")
            self.assertIn('UI_REPLAY_APPLIED tick=51 slot=1 op=72 result=refused what=AbortMission:gone', uirep.values(g.logs))
            self.assertEqual(uirep.values(g.results), ['50:1', '51:0'])
        lua.execute("DUE={[52]='2:72:01'};S.apply(52)")
        self.assertEqual(g.FAILED, 'ui_lua_op')

    def test_the_frame_logs_captures_state_and_status_and_the_receipt_carries_the_managers(self):
        lua, g = session(1, extra="{active_mission=function() return ACTIVE or '0' end}")
        lua.execute("MIS_ROWS='118:72:AbortMission:9001,118:73:SelectDialogOption:0';r1=S.frame(119)")
        lua.execute("r2=S.frame(120);MIS_STATE='missions=1 offers=0 conversation=4.1';ACTIVE='9001';r3=S.frame(121)")
        logs = uirep.values(g.logs)
        self.assertIn('UI_MISSIONS_CAPTURED tick=118 what=AbortMission id=9001 op=72 via=native', logs)
        self.assertIn('UI_MISSIONS_CAPTURED tick=118 what=SelectDialogOption id=0 op=73 via=native', logs)
        states = [l for l in logs if l.startswith('UI_MISSIONS_STATE')]
        self.assertEqual(states, ['UI_MISSIONS_STATE tick=119 missions=0 offers=1 conversation=1.0 active=0',
                                  'UI_MISSIONS_STATE tick=121 missions=1 offers=0 conversation=4.1 active=9001'])
        self.assertIn('UI_MISSIONS_STATUS tick=120 ui_missions=armed', logs)
        self.assertTrue(g.r1.endswith('|UIMIS_1:o1/c1.0'))
        lua, g = session(1, mask=256)
        lua.execute('r=S.frame(120)')
        self.assertNotIn('UIMIS', g.r)
        self.assertFalse(any('UI_MISSIONS' in l for l in uirep.values(g.logs)))


SCRIPT_MOCK = r'''
  OFFERS={['9001']={name='X4LAN test offer',actor='500'},['9002']={name='Other',actor='501'}}
  MISSIONS={{id='9003',name='Other mission'},{id='9001',name='X4LAN test mission'}}
  env.GetMissionOfferDetails=function(luaid)
    local o=OFFERS[ids[luaid]];local out={o.name};for i=2,21 do out[i]=false end;out[22]=make_id(o.actor);return unpack(out,1,22) end
  env.GetNumMissions=function() return #MISSIONS end
  env.GetMissionDetails=function(i) return MISSIONS[i].id,MISSIONS[i].name end
  C.GetNumCurrentMissionOffers=function(bbs) return bbs and 0 or 2 end
  C.GetCurrentMissionOffers=function(list,n,bbs) list[0]=9002ULL;list[1]=9001ULL;return 2 end
  C.SetActiveMission=function(id) stock_calls[#stock_calls+1]='SetActiveMission:'..tostring(id);return true end
  C.AbortMission=function(id) stock_calls[#stock_calls+1]='AbortMission:'..tostring(id) end
  C.StartBriefing=function(id,t,s) stock_calls[#stock_calls+1]='StartBriefing:'..tostring(id)..':'..t..':'..tostring(s) end
  C.StopBriefing=function(id,s) stock_calls[#stock_calls+1]='StopBriefing:'..tostring(id)..':'..tostring(s) end
  C.MissionBriefingInteractButtonClicked=function(id) stock_calls[#stock_calls+1]='Button:'..tostring(id) end
  tools={gate=gate,C=C,env=env,own_slot=1,slot_lua=function(s) return make_id(tostring(1000+s)) end,saved_lua=function(s) return make_id(s) end}
  tools.missions=X4LAN_UI_REPLAY_CORE.mission_tools(C,env)
'''


class ScriptTests(unittest.TestCase):
    def test_the_ops_call_the_stock_entries_as_the_menus_do_and_the_fixture_is_canonical(self):
        lua, g = uirep.client()
        lua.execute(MOCK + SCRIPT_MOCK + r'''
          env.ConvertStringTo64Bit=function(d) return tonumber(d)+0ULL end
          plan={{0,'mis_fixture',1},{1,'offer_accept'},{2,'offer_decline'},{3,'briefing','offer'},{4,'briefing_stop','mission'},
            {5,'briefing_button','mission'},{6,'mis_active'},{7,'mis_none'},{8,'mis_abort'},{9,'conv_start','fixture'},
            {10,'conv_start','0000000000000abc','Other'},{11,'dialog',2},{12,'dialog_native',3},{13,'conv_cancel'},{14,'mis_deliver',2}}
          marks={}
          S=missions_session(1,256+2048+16384,{script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools),local_mark=function(on) marks[#marks+1]=on end})
          for t=40,54 do S.frame(t) end
        ''')
        calls = uirep.values(g.stock_calls)
        # The fixture: the probe's own call (AddUITriggeredEvent runs at once), no person's mark around it.
        self.assertEqual(calls[0], 'AddUITriggeredEvent:X4LAN_UiMissions/Fixture')
        self.assertEqual(uirep.values(g.marks), [0, 1] * 14)
        # The mock's ui_replay_local is 0 (the frame): the wrapped calls pass to the stock function, as on a mocked client.
        self.assertEqual(calls[1:], ['SignalObject:500/accept/id:9001', 'SignalObject:500/decline/id:9001',
                                     'StartBriefing:9001ULL:' + BRIEFING_FIXTURE_TEXTURE + ':false', 'StopBriefing:9001ULL:false', 'Button:9001ULL',
                                     'SetActiveMission:9001ULL', 'SetActiveMission:0', 'AbortMission:9001ULL',
                                     'StartConversationFromMenu:X4LAN_Talk,id:500', 'StartConversationFromMenu:Other,id:0000000000000abc',
                                     'SelectDialogOption:2', 'SelectDialogOption:3', 'CancelConversation:',
                                     'SignalObject:1002/ware_mission_delivery/id:9001'])   # wares handed over at slot 2's ship
        logs = uirep.values(g.logs)
        self.assertFalse([l for l in logs if 'UI_REPLAY_SCRIPT' in l and 'ok=false' in l], logs)
        self.assertTrue(any('UI_REPLAY_SCRIPT tick=41 op=offer_accept ok=true result=9001' in l for l in logs))

    def test_a_missing_fixture_is_named(self):
        lua, g = uirep.client()
        lua.execute(MOCK + SCRIPT_MOCK + r'''
          OFFERS['9001']=nil;C.GetCurrentMissionOffers=function(list,n,bbs) list[0]=9002ULL;return 1 end;C.GetNumCurrentMissionOffers=function(bbs) return bbs and 0 or 1 end
          S=missions_session(1,256+2048,{script=X4LAN_UI_REPLAY_CORE.script({{0,'offer_accept'},{1,'mis_abort'}},40,tools)})
          MISSIONS={}
          for t=40,41 do S.frame(t) end
        ''')
        logs = uirep.values(g.logs)
        self.assertTrue(any('op=offer_accept ok=false' in l and 'no mission offer named X4LAN test offer' in l for l in logs))
        self.assertTrue(any('op=mis_abort ok=false' in l and 'no mission named X4LAN test mission' in l for l in logs))


PROBE_MISSIONS = uirep.PROBE_MOCK + r'''
  gate.ui_guard_pins=function() return 1 end
  gate.ui_guard=function(mask) ui_calls[#ui_calls+1]='guard:'..mask;return 1,282 end
  gate.ui_guard_refusals=function() return nil end
  gate.ui_guard_status=function() return 'ui_guard=live' end
  gate.runtime_ids_probe=function(on) end
  gate.ui_replay_local=function() return 0 end
  gate.ui_replay_saved=function() return nil end
  gate.ui_missions=function() ui_calls[#ui_calls+1]='missions';if MARM then return 0,MARM end;return 1 end
  gate.ui_missions_rows=function() return nil end
  gate.ui_missions_state=function() return 'missions=0 offers=0 conversation=1.0' end
  gate.ui_missions_status=function() return 'ui_missions=armed' end
  gate.ui_missions_frame=function() return 'UIMIS_1:o0/c1.0' end
  gate.ui_missions_cue_ref=function() return nil end
  gate.ui_missions_cue_resolve=function() return nil,'gone' end
  for _,name in ipairs(X4LAN_UI_REPLAY_CORE.CONVERSATION) do _G[name]=function() end end
  SignalObject=function() end;AddUITriggeredEvent=function() end
  require('ffi').C.GetActiveMissionID=function() return 0ULL end
'''


class ProbeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import test_native_gate_pilot_stock as stock
        cls.stock = stock

    def client(self, slot=1, prelude=PROBE_MISSIONS, **extra):
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['events', 'missions', 'conversation'],
                   native_gate_ui_guard='all')
        cfg.update(extra)
        return self.stock.StockClient(slot, slots_all=True, prelude=prelude, **cfg)

    def test_the_families_arm_after_the_guard_and_their_receipt_joins(self):
        clients = [self.client(1), self.client(2)]
        self.stock.run(clients, 12)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            calls = c.values('ui_calls')
            self.assertEqual(calls[calls.index(f'arm:{MASK}')+1:calls.index(f'arm:{MASK}')+3], ['guard:65535', 'missions'])
            logs = c.values('logs')
            self.assertTrue(any(f'UI_MISSIONS_ARMED slot={c.slot} families={MASK}' in line for line in logs))
            self.assertTrue(any('UI_MISSIONS_STATE' in line and 'active=0' in line for line in logs))
            self.assertTrue(any('|UIMIS_1:o0/c1.0' in data for data in c.values('hashes')))

    def test_a_refusal_stops_the_arming(self):
        c = self.client(prelude=PROBE_MISSIONS + "MARM='ui_missions_need_guard_group'")
        self.assertTrue(any('ui missions refused: ui_missions_need_guard_group' in line for line in c.errors()), c.values('logs')[-3:])
        c = self.client(prelude=PROBE_MISSIONS + 'gate.ui_missions=nil')
        self.assertTrue(any('ui missions refused: gate without ui_missions' in line for line in c.errors()), c.values('logs')[-3:])

    def test_off_nothing_is_asked(self):
        c = self.client(native_gate_ui_replay=['events'])
        self.stock.run([c], 12)
        self.assertNotIn('missions', c.values('ui_calls'))
        self.assertFalse(any('UI_MISSIONS' in line for line in c.values('logs')))


# Personal missions per player (players/missions/mission_owners.h) on the mocked gate, with the real join core: its arming after the
# UI replay, its join state line on a saver and its restore on a joiner.
PROBE_MPP = PROBE_MISSIONS + (ROOT/'tools/dev/native_gate_join_core.lua').read_text(encoding='utf-8') + r'''
  mpp_calls={}
  gate.script_rng=function() return 1 end;gate.script_rng_own_entries=function() end
  gate.script_rng_status=function() return 'script_rng=armed' end
  gate.missions_per_player=function(on) mpp_calls[#mpp_calls+1]='arm:'..tostring(on);if MPP_REFUSE then return 0 end;return 1 end
  gate.mpp_status=function() return 'armed=1 owners=0' end
  gate.mpp_state=function() return 'v2|2:1615a0|' end
  gate.mpp_restore=function(text) mpp_calls[#mpp_calls+1]='restore:'..tostring(text);return MPP_RESTORE_REFUSE and 0 or 1 end
'''


class MissionsPerPlayerProbeTests(ProbeTests):
    def mpp(self, prelude=PROBE_MPP, **extra):
        cfg = dict(native_gate_missions_per_player=True, native_gate_script_rng='key')
        cfg.update(extra)
        return self.client(2, prelude=prelude, **cfg)

    def test_it_arms_and_its_table_rides_the_join_state(self):
        c = self.mpp()
        self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        self.assertIn('arm:1', c.values('mpp_calls'))
        self.assertTrue(any('MISSIONS_PER_PLAYER_ARMED slot=2 armed=1 owners=0' in line for line in c.values('logs')))
        lua = c.lua
        text = lua.eval('X4LAN_JOIN_CORE.state_text()')
        self.assertIn('missions_per_player=v2|2:1615a0|', text.splitlines())
        lua.globals().MPP_TEXT = 'missions_per_player=v2|2:1615a0|'
        lua.execute("for name,p in pairs(X4LAN_JOIN_CORE.providers) do if name~='missions_per_player' then X4LAN_JOIN_CORE.providers[name]=nil end end;"
                    "X4LAN_JOIN_CORE.restore_text(MPP_TEXT)")
        self.assertIn('restore:v2|2:1615a0|', c.values('mpp_calls'))
        self.assertTrue(any('MISSIONS_PER_PLAYER_RESTORED' in line for line in c.values('logs')))
        lua.execute('MPP_RESTORE_REFUSE=true')
        ok, why = lua.eval('pcall(X4LAN_JOIN_CORE.restore_text,MPP_TEXT)')
        self.assertFalse(ok)                                      # a refused table stops the joiner, loudly
        self.assertIn('missions per player refused the saver table v2|2:1615a0|', why)

    def test_what_an_owned_cue_shows_is_armed_with_it(self):
        # presentation/ui/menus/md_presentation.h (help texts, notifications, menus, music of an owned cue on its owner's client only):
        # armed right after missions per player when the gate has it; a refusal stops the arming; an older gate goes without.
        shows = PROBE_MPP + r'''
          gate.md_presentation=function(on) mpp_calls[#mpp_calls+1]='presentation:'..tostring(on);return MDP_REFUSE and 0 or 1 end
          gate.md_presentation_status=function() return 'armed=1 installed=11/11 ran=0 skipped=0 why=-' end
        '''
        c = self.mpp(prelude=shows)
        self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        calls = c.values('mpp_calls')
        self.assertLess(calls.index('arm:1'), calls.index('presentation:1'))
        self.assertTrue(any('OWNER_PRESENTATION_ARMED slot=2 armed=1 installed=11/11' in line for line in c.values('logs')))
        c = self.mpp(prelude=shows + 'MDP_REFUSE=true')
        self.assertTrue(any('owner presentation refused: armed=1 installed=11/11' in line for line in c.errors()), c.values('logs')[-3:])
        c = self.mpp()   # a gate without it
        self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        self.assertFalse(any('OWNER_PRESENTATION' in line for line in c.values('logs')))
        c = self.mpp(prelude=shows, native_gate_missions_per_player=False)
        self.assertFalse(any(call.startswith('presentation') for call in c.values('mpp_calls')))

    def test_a_continued_session_gives_each_slot_its_active_mission_back(self):
        # x4ls continue: a save holds the manager's active mission only (slot 1's); slot k's comes back at the continue's
        # claim tick, right after the saved claims (live rk15, 25 Nov: no course and no Shift+A target until the player
        # chose one again). Not before the first tick: X4's mission list is empty there (live rk21, 27 Nov: missions=0, players
        # 2 and 3 had no active mission). Missions 11 (slot 1's), 12 (slot 2's plot), 13 (nobody's), 14 (slot 2's other
        # one), 15 (slot 3's plot), 16 (slot 8's plot), each with its main type (GetMissionDetails' 6th); the list only from
        # tick 1 on.
        active = PROBE_MPP + r'''
          gate.mpp_first=function(name,k) if name==nil then return 'first=2/0 owned=2' end mpp_calls[#mpp_calls+1]='first:'..name..':'..tostring(k);return 1 end
          gate.mpp_owner=function(text) return ({['11']=1,['12']=2,['14']=2,['15']=3,['16']=8})[text] or 0 end
          gate.mpp_claim=function(k,id) mpp_calls[#mpp_calls+1]='claim:'..k..':'..id;return 1 end
          gate.ui_replay_bypass=function() end
          gate.mpp_active_set=function(k,id) mpp_calls[#mpp_calls+1]='active:'..k..':'..id..'@'..state.issued;return ACTIVE_REFUSE and 0 or 1 end
          GetNumMissions=function() return state.issued>0 and 6 or 0 end
          GetMissionDetails=function(i) local t=({'plot','plot','guidance','upkeep','plot','plot'})[i];if t then return 10+i,'mission '..(10+i),'',0,'',t end end
          -- the continue's asks of the saved owners (x4lan_owners_match on the galaxy), answered below as the MD would
          match_asks={}
          require('ffi').C.GetPlayerGalaxyID=function() return 77 end
          SignalObject=function(object,name,value,ask) if name=='x4lan_owners_match' then match_asks[#match_asks+1]=ask end end
        '''
        cont = dict(native_gate_missions_per_player=True, native_gate_script_rng='key', native_gate_plot_owned=[['Story_Yaki_P2', 2]])

        def go(slots, prelude=active, clients=2, **extra):
            c = self.client(2, prelude=prelude, native_gate_continue={'name': 'c1-t3600', 'slots': slots}, **dict(cont, **extra))
            self.assertFalse(any(call.startswith(('active', 'restore')) for call in c.values('mpp_calls')))   # nothing before the first tick
            c.lua.execute("registered['X4LAN_Milestones.Owner2'](nil,'101');registered['X4LAN_Milestones.OwnersEnd'](nil,1)")
            # the slots the continue walks (the harness's wire has two clients; the walk reads the session's count)
            c.lua.execute('X4LAN_CONFIG.native_gate_clients=%d' % clients)
            for tick in range(1, 40):
                c.tick(tick, ['', ''])
                if tick == 2:   # the MD's answers: no saved owner for any of them (the plots are their slots' by name)
                    c.lua.execute("for _,j in ipairs(match_asks or {}) do registered['X4LAN_Milestones.Match'](nil,j..':0') end")
            return c, c.values('mpp_calls'), c.values('logs')

        # the saved one: the 4th of the list, an upkeep mission; after the saved claims, at the same tick
        c, calls, logs = go({2: {'active': [4, 'upkeep']}})
        self.assertEqual(c.errors(), [], logs[-3:])
        self.assertTrue(any('SAVE_OWNERS restored' in line and 'missions=6/6 ask_failed=0 mission_claimed=0' in line for line in logs))
        self.assertIn('active:2:14@32', calls)
        self.assertLess(calls.index('claim:2:101'), calls.index('active:2:14@32'))
        self.assertTrue(any('CONTINUE_ACTIVE name=c1-t3600 tick=32 missions=6 slots=2:saved:14:upkeep restored=1' in line for line in logs), logs[-3:])
        # a save without the row (or the list changed): the slot's one plot mission
        for slots in ({}, {2: {'active': [3, 'upkeep']}}):
            c, calls, logs = go(slots)
            self.assertIn('active:2:12@32', calls)
            self.assertTrue(any(('slots=2:own_plot:12:plot' if not slots else 'slots=2:saved_gone>own_plot:12:plot') in line
                                for line in logs), logs[-3:])
        # every slot 2..N: slots 3 and 8 of an eight-player game, each its own (slot 3's saved one, slot 8's one plot)
        c, calls, logs = go({2: {'active': [2, 'plot']}, 3: {'active': [5, 'plot']}}, clients=8)
        self.assertEqual(c.errors(), [], logs[-3:])
        self.assertTrue({'active:2:12@32', 'active:3:15@32', 'active:8:16@32'} <= set(calls), calls)
        self.assertTrue(any('slots=2:saved:12:plot,3:saved:15:plot,4:none:-:-,5:none:-:-,6:none:-:-,7:none:-:-,8:own_plot:16:plot restored=3'
                            in line for line in logs), logs[-3:])
        # another slot's mission is never taken; nothing of its own: none, nothing set
        c, calls, logs = go({2: {'active': [1, 'plot']}}, prelude=active + "gate.mpp_owner=function(text) return text=='11' and 1 or 0 end")
        self.assertFalse(any(call.startswith('active') for call in calls))
        self.assertTrue(any('slots=2:saved_gone:-:- restored=0' in line for line in logs), logs[-3:])
        # a pick the gate refuses (or a gate without the call), and saved ones with no list: loud
        for prelude, why in ((active + 'ACTIVE_REFUSE=true', 'refused=2'), (active + 'gate.mpp_active_set=nil', 'refused=2:no_gate'),
                             (active + 'GetNumMissions=function() return 0 end', 'missions=0')):
            c, calls, logs = go({2: {'active': [4, 'upkeep']}}, prelude=prelude)
            self.assertTrue(any('CONTINUE_ACTIVE_FAILED' in line and why in line for line in c.errors()), logs[-3:])

    def test_a_continued_session_shows_each_slots_active_mission_on_its_hud(self):
        # User, 6 Dec (save 001-t72920, player 2 in chapter 5 of its story): after the load the HUD's mission panel is left
        # with X4's one saved active mission, player 1's first one, as X4 tells the panel of a change only from its own
        # SetActiveMission and the gate's table (mpp_active_set) does not call it. So each slot's is made active once more by
        # X4's call, in its scope, 20 ticks into the pilot window (40): the gate's value to none, then the run.
        shown = PROBE_MPP + r'''
          gate.mpp_first=function(name) return name==nil and 'first=2/0 owned=2' or 1 end
          gate.mpp_owner=function(text) return ({['12']=2,['15']=3,['16']=8})[text] or 1 end
          gate.mpp_claim=function() return 1 end
          active_now={}
          gate.mpp_active_set=function(k,id)
            active_now[k]=id~='0' and id or nil
            mpp_calls[#mpp_calls+1]='active:'..k..':'..id..'@'..state.issued;return 1
          end
          gate.mpp_state=function()
            local out={}
            for k=2,8 do if active_now[k] then out[#out+1]=k..':'..string.format('%x',tonumber(active_now[k])) end end
            return 'v2||'..table.concat(out,',')
          end
          gate.mpp_scope=function(k) return NO_SCOPE==k and 0 or 1 end
          gate.mpp_unscope=function() return 1 end
          bypassed=0
          gate.ui_replay_bypass=function(on) bypassed=on end
          gate.ui_missions_cue_ref=function(id) return GONE~=id and string.format('%024x',tonumber(id)) or nil end
          gate.ui_missions_run=function(k,hex)
            assert(bypassed==1 and not active_now[k],'outside the bypass, or the mission still active')
            mpp_calls[#mpp_calls+1]='run:'..k..':'..hex..'@'..state.issued
            if RUN_REFUSE then return 1,'SetActiveMission('..tonumber(hex:sub(3),16)..')=0' end
            active_now[k]=tostring(tonumber(hex:sub(3),16))
            return 1,'SetActiveMission('..active_now[k]..')=1'
          end
          GetNumMissions=function() return state.issued>0 and 6 or 0 end
          GetMissionDetails=function(i) if i<=6 then return 10+i,'mission '..(10+i),'',0,'','plot' end end
          match_asks={}
          require('ffi').C.GetPlayerGalaxyID=function() return 77 end
          SignalObject=function(object,name,value,ask) if name=='x4lan_owners_match' then match_asks[#match_asks+1]=ask end end
        '''

        def go(prelude='', clients=2, **extra):
            slots = {k: {'active': [i, 'plot']} for k, i in ((2, 2), (3, 5), (8, 6)) if k <= clients}
            c = self.client(2, prelude=shown + prelude, native_gate_continue={'name': 'c1-t3600', 'slots': slots}, **dict(
                dict(native_gate_missions_per_player=True, native_gate_script_rng='key', native_gate_plot_owned=[['Story_Yaki_P2', 2]]), **extra))
            c.lua.execute("registered['X4LAN_Milestones.OwnersEnd'](nil,0);X4LAN_CONFIG.native_gate_clients=%d;X4LAN_CONFIG.native_gate_pilot_window={40,100000}" % clients)
            for tick in range(1, 64):
                c.tick(tick, ['', ''])
                if tick == 2:
                    c.lua.execute("for _,j in ipairs(match_asks) do registered['X4LAN_Milestones.Match'](nil,j..':0') end")
            return c, [call for call in c.values('mpp_calls') if call.startswith(('active', 'run'))], c.values('logs')

        c, calls, logs = go()
        ref = {k: '02' + '%024x' % m for k, m in ((2, 12), (3, 15), (8, 16))}
        self.assertEqual(c.errors(), [], logs[-3:])
        self.assertEqual(calls, ['active:2:12@32', 'active:2:0@60', 'run:2:%s@60' % ref[2]])   # once
        self.assertTrue(any('CONTINUE_ACTIVE_SHOWN name=c1-t3600 tick=60 slots=2:12:set' in line for line in logs), logs[-3:])
        # every slot 2..8, each its own
        c, calls, logs = go(clients=8)
        self.assertEqual([call for call in calls if call.startswith('run')], ['run:%d:%s@60' % (k, ref[k]) for k in (2, 3, 8)])
        # what X4 would not take leaves the gate's value as it was, and is said on screen
        for prelude, why, runs in (("RUN_REFUSE=true", 'refused:SetActiveMission(12)=0', 1), ("NO_SCOPE=2", 'no_scope', 0), ("GONE='12'", 'gone', 0)):
            c, calls, logs = go(prelude)
            self.assertEqual(len([call for call in calls if call.startswith('run')]), runs)
            self.assertEqual(c.lua.eval('active_now[2]'), '12', why)
            self.assertTrue(any('CONTINUE_ACTIVE_FAILED' in line and '2:12:' + why in line for line in c.errors()), logs[-3:])

    def test_a_continue_takes_another_players_mission_away_from_player_1(self):
        # The user's save of 7 Dec: X4's own active mission, which a continue gives player 1, was player 2's cadet story (a
        # build before players/missions/mission_owners.h mpp_active_keep kept it when player 1's guidance ended), and player 1's HUD led
        # to player 2's satellite. At the claim tick, after the slots' own: X4's SetActiveMission(0) as player 1 under the
        # replay's bypass (the HUD's panel hears X4's call only), then the gate's table (mpp_active_repair, every slot).
        prelude = PROBE_MPP + r'''
          gate.mpp_first=function(name) return name==nil and 'first=2/0 owned=2' or 1 end
          gate.mpp_owner=function(text) return ({['11']=1,['12']=2,['15']=3})[text] or 0 end
          gate.mpp_claim=function() return 1 end
          gate.mpp_active_set=function(k,id) mpp_calls[#mpp_calls+1]='active:'..k..':'..id..'@'..state.issued;return 1 end
          gate.mpp_active_of=function(k) return k==1 and A1 or '0' end
          gate.mpp_active_repair=function() mpp_calls[#mpp_calls+1]='repair@'..state.issued;return REPAIRED or '-' end
          bypassed=0
          gate.ui_replay_bypass=function(on) bypassed=on end
          gate.ui_missions_run=function(k,hex)
            assert(bypassed==1,'outside the bypass')
            mpp_calls[#mpp_calls+1]='run:'..k..':'..hex..'@'..state.issued
            return 1,'SetActiveMission(0)=1'
          end
          GetNumMissions=function() return state.issued>0 and 6 or 0 end
          GetMissionDetails=function(i) if i<=6 then return 10+i,'mission '..(10+i),'',0,'','plot' end end
          match_asks={}
          require('ffi').C.GetPlayerGalaxyID=function() return 77 end
          SignalObject=function(object,name,value,ask) if name=='x4lan_owners_match' then match_asks[#match_asks+1]=ask end end
        '''

        def go(extra=''):
            c = self.client(2, prelude=prelude + extra, native_gate_continue={'name': 'c1-t3600', 'slots': {2: {'active': [2, 'plot']}}},
                            native_gate_missions_per_player=True, native_gate_script_rng='key', native_gate_plot_owned=[['Story_Yaki_P2', 2]])
            c.lua.execute("registered['X4LAN_Milestones.OwnersEnd'](nil,0)")
            for tick in range(1, 40):
                c.tick(tick, ['', ''])
                if tick == 2:
                    c.lua.execute("for _,j in ipairs(match_asks) do registered['X4LAN_Milestones.Match'](nil,j..':0') end")
            return c, c.values('mpp_calls'), c.values('logs')

        none = 'run:1:02%s@32' % ('00' * 12)
        c, calls, logs = go("A1='12' REPAIRED='1:c'")
        self.assertEqual(c.errors(), [], logs[-3:])
        self.assertLess(calls.index('active:2:12@32'), calls.index(none))
        self.assertLess(calls.index(none), calls.index('repair@32'))
        self.assertTrue(any('CONTINUE_ACTIVE name=c1-t3600 tick=32' in line and 'restored=1 slot1=slot2:12:set repaired=1:c' in line
                            for line in logs), logs[-3:])
        for a1 in ('11', '13', '0'):   # player 1's own, nobody's, none: X4 is not called; the repair finds nothing
            c, calls, logs = go("A1='%s'" % a1)
            self.assertFalse(any(call.startswith('run:1') for call in calls), calls)
            self.assertIn('repair@32', calls)
            self.assertTrue(any('restored=1 slot1=own repaired=-' in line for line in logs), logs[-3:])
        # a slot 3's mission alike; a gate without the calls (an older DLL): said, nothing else
        c, calls, logs = go("A1='15'")
        self.assertIn(none, calls)
        self.assertTrue(any('slot1=slot3:15:set' in line for line in logs), logs[-3:])
        c, calls, logs = go("A1='12' gate.mpp_active_of=nil gate.mpp_active_repair=nil")
        self.assertFalse(any(call.startswith('run:1') for call in calls), calls)
        self.assertTrue(any('slot1=own repaired=no_gate' in line for line in logs), logs[-3:])

    def test_every_hud_is_told_of_the_active_mission_once(self):
        # presentation/ui/hud_events.h: a player 2..N without an active mission (and a late joiner) had player 1's on its HUD. Told on
        # every client at one tick: 24 into the window (38 at the earliest, behind a continue's active missions of 32).
        told = PROBE_MPP + r'''
          gate.hud_mission=function() mpp_calls[#mpp_calls+1]='hud@'..state.issued;return HUD_REFUSE and 0 or 1 end
          gate.hud_event_status=function() return 'why=x' end
        '''
        for slot in (1, 2):
            for prelude, done in (('', 1), ('HUD_REFUSE=true', 0)):
                c = self.client(slot, prelude=told + prelude, native_gate_missions_per_player=True, native_gate_script_rng='key')
                for tick in range(1, 60):
                    c.tick(tick, ['', ''])
                self.assertEqual(c.errors(), [])
                self.assertEqual([call for call in c.values('mpp_calls') if call.startswith('hud')], ['hud@38'])
                self.assertTrue(any('HUD_MISSION tick=38 why=window told=%d why=x' % done in line for line in c.values('logs')))
        c = self.client(2, prelude=told, native_gate_missions_per_player=False)
        for tick in range(1, 60):
            c.tick(tick, ['', ''])
        self.assertFalse(any(call.startswith('hud') for call in c.values('mpp_calls')))

    def test_hud_refreshes_when_foreign_active_mission_is_refused(self):
        # Defense-in-depth (issue #36): whenever mpp_active_refused increments (e.g. X4 auto-selects another
        # player's mission on completion/abort and mpp_active_keep silently reverts MPP_MGR_ACTIVE), every client
        # calls gate.hud_mission() at the same tick so cockpit HUD never stays stuck on the foreign mission.
        told = PROBE_MPP + r'''
          REFUSED=0
          gate.mpp_status=function() return 'armed=1 owners=2 active_refused='..REFUSED..'/0' end
          gate.hud_mission=function() mpp_calls[#mpp_calls+1]='hud@'..state.issued;return 1 end
          gate.hud_event_status=function() return 'why=x' end
        '''
        for slot in (1, 2):
            c = self.client(slot, prelude=told, native_gate_missions_per_player=True, native_gate_script_rng='key')
            for tick in range(1, 55):
                if tick == 45:
                    c.lua.execute('REFUSED=1')
                c.tick(tick, ['', ''])
            self.assertEqual(c.errors(), [])
            self.assertEqual([call for call in c.values('mpp_calls') if call.startswith('hud')], ['hud@38', 'hud@45'])
            self.assertTrue(any('HUD_MISSION tick=45 why=refused told=1 why=x' in line for line in c.values('logs')))

    def test_hud_looks_again_when_a_course_goes_on(self):
        # The mission under a player's course ended and the course goes on: that client's HUD heard X4's change ('no
        # mission'), so it is told once more, outside every scope. With a refused mission in the same frame: once. The two
        # numbers come out of the row's text, or with X4MP_V3_PROBE part 4 as numbers: the same looks at the same steps.
        told = PROBE_MPP + r'''
          REFUSED,KEPT=0,0
          gate.mpp_status=function() return 'armed=1 active_refused='..REFUSED..'/0 coursemsg=4/1/'..KEPT..' x=1' end
          gate.hud_mission=function() mpp_calls[#mpp_calls+1]='hud@'..state.issued;return 1 end
          gate.hud_event_status=function() return 'why=x' end
        '''
        numbers = r'''
          asked,row={},gate.mpp_status
          gate.mpp_status=function(what) if what=='counts' then asked[#asked+1]=state.issued;return REFUSED,KEPT end;return row() end
          gate.path_parallel_status=function(what) return what=='v3_probe' and 1 or 'pp=1' end
        '''
        for slot, prelude in ((1, told), (2, told), (1, told + numbers), (2, told + numbers)):
            c = self.client(slot, prelude=prelude, native_gate_missions_per_player=True, native_gate_script_rng='key')
            for tick in range(1, 60):
                if tick == 45:
                    c.lua.execute('KEPT=1')
                if tick == 50:
                    c.lua.execute('REFUSED=1;KEPT=2')
                c.tick(tick, ['', ''])
            self.assertEqual(c.errors(), [])
            calls = [call for call in c.values('mpp_calls') if call.startswith('hud')]
            self.assertEqual(calls, ['hud@38', 'hud@45', 'hud@50'])
            self.assertTrue(any('HUD_MISSION tick=45 why=course told=1 why=x' in line for line in c.values('logs')))
            if prelude != told:
                self.assertEqual(c.values('asked')[-3:], [57, 58, 59])

    def test_a_client_lists_its_own_missions(self):
        # Missions 11 (slot 1's), 12 (slot 2's), 13 (nobody's: e.g. a client's own guidance) in X4's list; the menus' two
        # readers answer the own slot's and nobody's, by index among those.
        lists = PROBE_MPP + r'''
          gate.mpp_owner=function(text) return ({['11']=1,['12']=2})[text] or 0 end
          GetNumMissions=function() return 3 end
          GetMissionDetails=function(i) if i>=1 and i<=3 then return 10+i,'mission '..(10+i) end end
        '''
        for slot, own in ((1, [11, 13]), (2, [12, 13])):
            c = self.client(slot, prelude=lists, native_gate_missions_per_player=True, native_gate_script_rng='key')
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            lua = c.lua
            self.assertEqual(lua.eval('GetNumMissions()'), 2)
            self.assertEqual([lua.eval(f'(GetMissionDetails({i}))') for i in (1, 2)], own)
            self.assertEqual(lua.eval('select(2,GetMissionDetails(2))'), 'mission 13')
            self.assertIsNone(lua.eval('GetMissionDetails(3)'))
            self.assertEqual(lua.eval('X4LAN_UI_REPLAY_STOCK.GetNumMissions()'), 3)   # the stock readers stay at hand
        c = self.client(2, prelude=lists)                              # off: X4's list as it is
        self.assertEqual(c.lua.eval('GetNumMissions()'), 3)

    def test_a_start_story_begins_in_its_slots_scope_once(self):
        # native_gate_story (the session overlay's line): 60 ticks into the pilot window every client names the start
        # script's cue to the gate and signals the galaxy inside slot 2's scope with the generation open; MD
        # (x4lan_story.xml, generated) signals that cue and the gate claims it there. Mocked gate: the order of the calls
        # and the row, not the game.
        story = PROBE_MPP + r'''
          story_calls={}
          gate.mpp_scope=function(k) story_calls[#story_calls+1]='scope:'..k;return STORY_NO_SCOPE and 0 or 1 end
          gate.mpp_unscope=function(k) story_calls[#story_calls+1]='unscope:'..k;return 1 end
          gate.mpp_generate=function(k) story_calls[#story_calls+1]='generate:'..k;return 1 end
          gate.mpp_story=function(k,path) story_calls[#story_calls+1]='story:'..k..(path and ':'..path or '');return STORY_UNCLAIMED and k==0 and 0 or 1 end
          gate.ui_replay_bypass=function(on) story_calls[#story_calls+1]='bypass:'..on end
          SignalObject=function(object,name,value) story_calls[#story_calls+1]='signal:'..tostring(name)..':'..tostring(value) end
          require('ffi').C.GetPlayerGalaxyID=function() return 77 end
        '''
        start = self.stock.WINDOW[0]
        cfg = dict(native_gate_story={2: 'GS_Terran1.Start'}, native_gate_missions_per_player_offers=False, native_gate_script_rng='key',
                   native_gate_missions_per_player=True)

        def run(clients, first, last, inputs=None):
            inputs = inputs or ['', '']
            for tick in range(first, last + 1):
                inputs = [c.tick(tick, inputs) for c in clients]
            return inputs

        clients = [self.client(1, prelude=story, **cfg), self.client(2, prelude=story, **cfg)]
        inputs = run(clients, 1, start + 59)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            self.assertFalse(any(call.startswith('signal:x4lan_story') for call in c.values('story_calls')))
        inputs = run(clients, start + 60, start + 62, inputs)
        for c in clients:   # every client, the same tick, whoever's story it is
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            calls = [call for call in c.values('story_calls') if not call.startswith('bypass')]
            at = calls.index('signal:x4lan_story:2')
            self.assertEqual(calls[at - 3:at + 4], ['scope:2', 'generate:2', 'story:2:GS_Terran1.Start', 'signal:x4lan_story:2', 'story:0',
                                                    'generate:0', 'unscope:2'])
            self.assertEqual(calls.count('signal:x4lan_story:2'), 1)
            self.assertTrue(any(f'MPP_STORY tick={start + 60} slot=2 why=window signalled' in line for line in c.values('logs')))
        # A slot with its own copies of stock plots (the list form): the story, then each copy, one cue per ask in one scope;
        # the i-th copy's signal carries k+100*i. A slot with copies only has false in the story's place.
        for value, expected in (({2: ['GS_Terran1.Start', 'X4Ep1_Mentor_Subscriptions_P2.Start']},
                                 ['scope:2', 'generate:2', 'story:2:GS_Terran1.Start', 'signal:x4lan_story:2', 'story:0',
                                  'story:2:X4Ep1_Mentor_Subscriptions_P2.Start', 'signal:x4lan_story:102', 'story:0', 'generate:0', 'unscope:2']),
                                ({2: [False, 'X4Ep1_Mentor_Subscriptions_P2.Start']},
                                 ['scope:2', 'generate:2', 'story:2:X4Ep1_Mentor_Subscriptions_P2.Start', 'signal:x4lan_story:102', 'story:0',
                                  'generate:0', 'unscope:2'])):
            listed = dict(cfg, native_gate_story=value)
            clients = [self.client(k, prelude=story, **listed) for k in (1, 2)]
            run(clients, 1, start + 62)
            for c in clients:
                self.assertEqual(c.errors(), [], c.values('logs')[-3:])
                calls = [call for call in c.values('story_calls') if not call.startswith('bypass')]
                at = calls.index('scope:2')
                self.assertEqual(calls[at:at + len(expected)], expected)
                self.assertTrue(any(f'MPP_STORY tick={start + 60} slot=2 why=window signalled cues={len(expected) // 3 - 1}' in line
                                    for line in c.values('logs')))
        # Slots 2 and 3 on one start (24 Nov): each plays its own copy of the start's story and of the plot after it
        # (native_gate_session_start.py build_spec), begun in its own scope, on every client at the same tick. (This
        # harness is a two-client wire; the begin reads the slots from the story line, not from the clients.)
        three = dict(cfg, native_gate_story={
            2: [False, 'GS_Terran1_P2.Start', 'Story_Yaki_P2.Start'], 3: [False, 'GS_Terran1_P3.Start', 'Story_Yaki_P3.Start']})
        clients = [self.client(k, prelude=story, **three) for k in (1, 2)]
        run(clients, 1, start + 62)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            calls = [call for call in c.values('story_calls') if not call.startswith('bypass')]
            for k in (2, 3):
                at = calls.index(f'scope:{k}')
                self.assertEqual(calls[at:at + 10], [f'scope:{k}', f'generate:{k}', f'story:{k}:GS_Terran1_P{k}.Start',
                                                     f'signal:x4lan_story:{100 + k}', 'story:0', f'story:{k}:Story_Yaki_P{k}.Start',
                                                     f'signal:x4lan_story:{200 + k}', 'story:0', 'generate:0', f'unscope:{k}'])
                self.assertTrue(any(f'MPP_STORY tick={start + 60} slot={k} why=window signalled cues=2' in line for line in c.values('logs')))
        # A slot whose scope cannot be entered: nothing is signalled, the row says so.
        clients = [self.client(k, prelude=story + 'STORY_NO_SCOPE=true', **cfg) for k in (1, 2)]
        run(clients, 1, start + 60)
        for c in clients:
            self.assertFalse(any(call.startswith('signal:x4lan_story') for call in c.values('story_calls')))
            self.assertTrue(any('MPP_STORY' in line and 'no_scope' in line for line in c.values('logs')))
        # The cue's frame did not come (the patch is not loaded, another name): the row says so, on every client alike.
        clients = [self.client(k, prelude=story + 'STORY_UNCLAIMED=true', **cfg) for k in (1, 2)]
        run(clients, 1, start + 60)
        for c in clients:
            self.assertTrue(any('MPP_STORY' in line and ' not_claimed ' in line for line in c.values('logs')))
        # A gate without the story call (an older DLL): refused by name, nothing signalled.
        clients = [self.client(k, prelude=story + 'gate.mpp_story=nil', **cfg) for k in (1, 2)]
        run(clients, 1, start + 60)
        for c in clients:
            self.assertFalse(any(call.startswith('signal:x4lan_story') for call in c.values('story_calls')))
            self.assertTrue(any('MPP_STORY' in line and 'gate_without_story' in line for line in c.values('logs')))
        # No story line: nothing.
        clients = [self.client(k, prelude=story, **dict(cfg, native_gate_story=None)) for k in (1, 2)]
        run(clients, 1, start + 60)
        for c in clients:
            self.assertFalse(any('MPP_STORY' in line for line in c.values('logs')))

    def test_refusals_and_off(self):
        c = self.mpp(native_gate_ui_replay=['missions', 'conversation'])   # no events family
        self.assertTrue(any('missions per player refused' in line for line in c.errors()), c.values('logs')[-3:])
        c = self.mpp(native_gate_script_rng=None)
        self.assertTrue(any('missions per player refused' in line for line in c.errors()), c.values('logs')[-3:])
        c = self.mpp(prelude=PROBE_MPP + 'MPP_REFUSE=true')
        self.assertTrue(any('missions per player refused' in line for line in c.errors()), c.values('logs')[-3:])
        c = self.mpp(native_gate_missions_per_player=False)       # the builder's explicit off (BUILDER_KEYS)
        self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        self.assertEqual(c.values('mpp_calls'), [])
        self.assertFalse(any('missions_per_player=' in line for line in c.lua.eval('X4LAN_JOIN_CORE.state_text()').splitlines()))


class OptionTests(unittest.TestCase):
    def test_rules(self):
        base = uirep.stock_config(native_gate_ui_replay="{'events','missions','conversation'}", native_gate_ui_guard="'all'")
        self.assertEqual(uirep.failures(base), [])
        self.assertEqual(uirep.failures(uirep.stock_config(native_gate_ui_replay="{'missions'}", native_gate_ui_guard="{'missions'}")), [])
        self.assertIn('native_gate_ui_replay missions needs native_gate_ui_guard with the missions group',
                      uirep.failures(uirep.stock_config(native_gate_ui_replay="{'missions'}")))
        self.assertIn('native_gate_ui_replay conversation needs native_gate_ui_guard with the conversation group',
                      uirep.failures(uirep.stock_config(native_gate_ui_replay="{'conversation'}", native_gate_ui_guard="{'missions'}")))


class BuilderTests(unittest.TestCase):
    ARGS = ['--players', '2', '--mode', 'coop', '--source', 'stock', '--present']

    def lines(self, *extra):
        args = uirep.players.defaults(uirep.players.build_parser().parse_args(['config', *self.ARGS, *extra]))
        return uirep.players.config_block(args)[0]

    def test_block_and_plan(self):
        lines = self.lines('--ui-replay', 'events,missions,conversation', '--ui-guard', 'all', '--ui-replay-script', '--window', '40', '900')
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'events','missions','conversation'}", lines)
        script = next(line for line in lines if 'native_gate_ui_replay_script' in line)
        for op in ("{60,'mis_fixture',1}", "{180,'offer_accept'}", "{540,'dialog_native',2}", "{660,'mis_abort'}", "{150,'offer_accept'}",
                   "{430,'dialog_native',1}"):
            self.assertIn(op, script)
        self.assertEqual(script.count("'mis_fixture'"), 2)        # both clients, the same tick
        with self.assertRaises(ValueError):
            self.lines('--ui-replay', 'missions', '--ui-guard', 'trade')
        with self.assertRaises(ValueError):
            self.lines('--ui-replay', 'travel,missions', '--ui-guard', 'all', '--ui-replay-script', '--window', '40', '900')

    def test_missions_per_player(self):
        # players/missions/mission_owners.h: the option, slot 2's accept plan (slot 1 only makes the offer), and its refusals.
        lines = self.lines('--ui-replay', 'events,missions', '--ui-guard', 'all', '--ui-replay-script', '--window', '40', '900',
                           '--missions-per-player')
        self.assertIn('X4LAN_CONFIG.native_gate_missions_per_player = true', lines)
        script = next(line for line in lines if 'native_gate_ui_replay_script' in line)
        self.assertEqual(script, "X4LAN_CONFIG.native_gate_ui_replay_script = {{{60,'mis_fixture',1},{90,'mis_fixture',1},{150,'offer_accept'}},"
                                 "{{60,'mis_fixture',1},{90,'mis_fixture',1},{200,'offer_accept'},{400,'mis_none'},{450,'mis_active'},"
                                 "{600,'mis_abort'}}}")
        plain = self.lines('--ui-replay', 'events,missions', '--ui-guard', 'all', '--ui-replay-script', '--window', '40', '900')
        self.assertFalse(any('missions_per_player' in line for line in plain))
        self.assertIn("{180,'offer_accept'}", next(line for line in plain if 'native_gate_ui_replay_script' in line))
        for extra in (('--ui-replay', 'missions', '--ui-guard', 'all', '--missions-per-player'),
                      ('--ui-replay', '--ui-guard', 'all', '--missions-per-player'), ('--missions-per-player',)):
            with self.subTest(extra), self.assertRaises(ValueError) as caught:
                self.lines(*extra)
            self.assertIn('--missions-per-player', str(caught.exception))

    def test_the_overlay_brings_the_md_fixture(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)/'base'
            for sub in ('ui', 'md', 'native'):
                (base/sub).mkdir(parents=True)
            (base/'content.xml').write_text('<content/>', encoding='utf-8')
            source = (ROOT/'tests/test_native_gate_ui_guard.py').read_text(encoding='utf-8')
            self.assertIn("'md/native_gate_ui_replay.xml'", source)   # the guard's overlay test covers the copy; the condition names ours too
            players = (ROOT/'tools/dev/native_gate_players.py').read_text(encoding='utf-8')
            self.assertIn("{'events', 'missions', 'conversation'} & set(args.ui_replay.split(','))", players)


class HireMapTests(unittest.TestCase):
    """"Work somewhere else" on a crew page (6 Dec, the user's game, T12533): the map opens in its hire mode with a crew member's
    seed among its parameters, our capture of that opening raised "invalid runtime component ID" inside X4's menu helper,
    and the helper was left with a map neither open nor closed. Now the seed stays out of the captured event, no capture
    raises whatever it is handed, and the confirm (buttonHire's 'signal' branch, AssignHiredActor) is not taken for a
    conversation's hire. Mocked exports: the calls and the rows, not the game."""

    SLOTS = (1, 2, 3, 8)
    # X4's ConvertIDTo64Bit answers with a Lua number: a seed's is 1.2e+19, no ID's digits. BAD: values that are no ID.
    SEED = r"""
      seeds={}
      local convert=env.ConvertIDTo64Bit
      env.ConvertIDTo64Bit=function(u) local s=seeds[u];if type(s)=='function' then return s() end;if s~=nil then return s end;return convert(u) end
      function seed(value) local u=newproxy(true);seeds[u]=value;return u end
      PERSON=seed(12345678901234567890)
      BAD={{'number',seed(12345678901234567890)},{'negative',seed(-5)},{'raises',seed(function() error('ConvertIDTo64Bit(): invalid id.') end)},
           {'nothing',seed(function() return nil end)},{'int64',ffi.new('int64_t',-5)}}
      -- helper.lua's showMenuCallback, the part that matters: the marks, the event, then the menu's own opening
      function show(menu)
        if menu.shown then return 'dead' end
        menu.shown=true
        env.AddUITriggeredEvent(menu.name,'',menu.param)
        menu.drawn=true
        return 'drawn'
      end
    """

    def session(self, slot):
        lua, g = uirep.client()
        lua.execute(MOCK)
        lua.execute(ConversationTests.OWNER)
        lua.execute(self.SEED)
        lua.execute(f"missions_session({slot},{MASK},{{mpp=true,conv_slots=true,galaxy=function() return make_id('777') end,menus=function() return MENUS end}});LOCAL=1;S.tick=100")
        return lua, g

    def refusals(self, g):
        return [l for l in uirep.values(g.logs) if l.startswith('UI_REPLAY_REFUSED')]

    def test_the_hire_map_of_a_crew_member_opens_and_its_opening_is_captured(self):
        for slot in self.SLOTS:
            lua, g = self.session(slot)
            lua.execute("MAP={name='MapMenu',param={0,0,true,make_id('100'),nil,'hire',{'signal',make_id('100'),0,PERSON}}};answer=show(MAP)")
            self.assertEqual((g.answer, self.refusals(g)), ('drawn', []))
            self.assertTrue(lua.eval("MAP.param[7][4]==PERSON"))                # the menu's own parameters as they were
            pushed = uirep.values(g.pushed)
            self.assertEqual((len(pushed), pushed[0][1]), (1, 0x47))
            lua.execute("ARGS,N=X4LAN_UI_REPLAY_CORE.decode_call(pushed[1][2]:sub(3),S.ctx)")
            self.assertEqual((g.N, g.ARGS[1], g.ARGS[2]), (3, 'MapMenu', ''))
            self.assertEqual(lua.eval("ids[ARGS[3][4]]..','..ARGS[3][6]..','..ARGS[3][7][1]..','..ids[ARGS[3][7][2]]..','..ARGS[3][7][3]..','..tostring(ARGS[3][7][4])"),
                             '100,hire,signal,100,0,nil')
            for client in (1, slot):                                            # and replayed, everywhere
                lua2, g2 = self.session(client)
                lua2.execute(f"LOCAL=0;DUE={{[110]='{slot}:71:{pushed[0][2]}'}};S.apply(110)")
                self.assertIn('AddUITriggeredEvent:MapMenu/', uirep.values(g2.stock_calls))
                self.assertEqual((uirep.values(g2.results), g2.FAILED), (['110:1'], None))

    def test_the_hire_map_of_a_person_who_is_there_is_captured_whole(self):
        for slot in self.SLOTS:
            lua, g = self.session(slot)
            lua.execute("MAP={name='MapMenu',param={0,0,true,make_id('100'),nil,'hire',{'signal',make_id('200'),0}}};answer=show(MAP)")
            self.assertEqual((g.answer, self.refusals(g), len(uirep.values(g.pushed))), ('drawn', [], 1))
            lua.execute("ARGS=X4LAN_UI_REPLAY_CORE.decode_call(pushed[1][2]:sub(3),S.ctx)")
            self.assertEqual(lua.eval("ids[ARGS[3][7][2]]"), '200')

    def test_only_the_hire_maps_seed_is_left_out(self):
        lua, g = self.session(2)
        for call in ("'MapMenu','',{0,0,true,make_id('100'),nil,'sellships',{1,2,3,4}}", "'MapMenu','menu_close',{[6]='hire',[7]={[4]=4}}",
                     "'OtherMenu','',{[6]='hire',[7]={[4]=4}}"):
            lua.execute(f"pushed={{}};env.AddUITriggeredEvent({call});ARGS=X4LAN_UI_REPLAY_CORE.decode_call(pushed[1][2]:sub(3),S.ctx)")
            self.assertEqual(lua.eval('ARGS[3][7][4]'), 4, call)
        lua.execute("pushed={};env.AddUITriggeredEvent('MapMenu','');env.AddUITriggeredEvent('MapMenu','',nil);env.AddUITriggeredEvent('MapMenu','',{0,0,true,nil,nil,'hire'})")
        self.assertEqual(len(uirep.values(g.pushed)), 3)

    def test_a_value_that_is_no_id_is_named_and_the_menu_goes_on(self):
        for slot in self.SLOTS:
            lua, g = self.session(slot)
            for i in range(1, lua.eval('#BAD') + 1):
                lua.execute(f"logs={{}};kind=BAD[{i}][1];M={{name='Menu'..kind,param={{0,0,{{BAD[{i}][2]}}}}}};answer=show(M)")
                self.assertEqual((g.answer, uirep.values(g.pushed)), ('drawn', []), g.kind)

    def test_the_row_names_the_call_the_value_and_its_type(self):
        lua, g = self.session(2)
        lua.execute("env.AddUITriggeredEvent('SomeMenu','',{PERSON})")
        self.assertRegex(self.refusals(g)[-1], r"^UI_REPLAY_REFUSED what=AddUITriggeredEvent why=bad_id\(userdata:userdata: \S+->number:1\.23\S*e\+19\) args=SomeMenu/$")
        lua.execute("env.SignalObject(make_id('100'),'x',ffi.new('int64_t',-5))")
        self.assertEqual(self.refusals(g)[-1], 'UI_REPLAY_REFUSED what=SignalObject why=bad_id(cdata:-5LL) args=x')
        # a component nobody else knows is what it was before
        lua.execute("env.SignalObject(make_id('777'),'x')")
        self.assertEqual(self.refusals(g)[-1], 'UI_REPLAY_REFUSED what=SignalObject why=unmapped args=x')

    def test_a_comm_with_a_crew_member_is_refused_without_raising(self):
        for slot in self.SLOTS:
            lua, g = self.session(slot)
            lua.execute("env.StartConversationFromMenu('default',{make_id('100'),PERSON})")
            self.assertTrue(self.refusals(g)[-1].startswith('UI_REPLAY_REFUSED what=StartConversationFromMenu why=bad_id('))
            self.assertEqual((uirep.values(g.pushed), uirep.values(g.stock_calls)), ([], []))

    def test_no_capture_raises_whatever_goes_wrong_in_it(self):
        for slot in self.SLOTS:
            lua, g = self.session(slot)
            lua.execute("gate.ui_replay_ref=function() error('boom') end;M={name='MapMenu',param={0,0,true,make_id('100')}};answer=show(M)")
            self.assertEqual(g.answer, 'drawn')
            self.assertRegex(self.refusals(g)[-1], r"^UI_REPLAY_REFUSED what=AddUITriggeredEvent why=error\(.*boom\) args=MapMenu/$")
        lua, g = uirep.client()                                                 # the orders family's calls
        lua.execute(self.SEED + "S=new_session({mask=4+128})")
        lua.execute("gate.ui_replay_queue_seen=function() return 0 end")
        for i in range(1, lua.eval('#BAD') + 1):
            self.assertEqual(lua.eval(f"env.CreateOrder(make_id('100'),'MoveWait',{{BAD[{i}][2]}})"), 0)
            lua.execute(f"env.SetOrderParam(make_id('100'),1,2,nil,BAD[{i}][2]);env.CreateOrder(BAD[{i}][2],'MoveWait',{{}})")
        self.assertEqual(uirep.values(g.pushed), [])

    # MapMenu.buttonHire, its two ways: the crew page's ('signal': the confirm alone) and a conversation's (the fee, the answer).
    BUTTON = r"""
      made={}
      C.AssignHiredActor=function(actor,target,post,role,check) made[#made+1]='assign:'..tostring(actor)..':'..tostring(target)..':'..tostring(post)..':'..tostring(role)..':'..tostring(check) end
      function button()
        MAP={name='MapMenu',mode='hire'}
        MAP.buttonHire=function()
          if MAP.modeparam[1]=='signal' then C.AssignHiredActor('person',7001,nil,'service',false)
          else env.ProceedFromMenu(MAP.modeparam[1],{make_id('200'),'service',false}) end
          return 'hired'
        end
        MENUS={MAP};S.wrap_hire_menus()
      end
    """

    def button_session(self, slot, owner, manager='1.0'):
        lua, g = self.session(slot)
        lua.execute(r"""
          gate.conversation_owner_status=function() return 'armed=1 why=- owner=%d since=0 left_idle=0 manager=%s taken=0' end
          gate.conversation_owner_may=function(k) if %d~=0 then return k==%d and 1 or 0 end;return k==1 and 1 or 0 end
        """ % (owner, manager, owner, owner))
        lua.execute(self.BUTTON + 'button()')
        return lua, g

    def test_the_confirm_for_a_crew_member_goes_through_for_every_player(self):
        for slot in self.SLOTS:
            for owner in (0, 1, 2):                                             # nobody talks, or somebody does
                lua, g = self.button_session(slot, owner, '4.1' if owner else '1.0')
                lua.execute("MAP.modeparam={'signal',make_id('100'),0,PERSON};answer=MAP.buttonHire()")
                self.assertEqual((g.answer, uirep.values(g.made)), ('hired', ['assign:person:7001:nil:service:false']))
                self.assertEqual((uirep.values(g.notices), self.refusals(g)), ([], []))
                self.assertIn('UI_MISSIONS_HIRE_SIGNAL tick=100 menu=MapMenu.buttonHire', uirep.values(g.logs))

    def test_a_conversations_hire_stays_its_owners(self):
        for params in ("{'g_hire',make_id('100'),1}", "{'signal',make_id('100'),1}", '{}', 'nil'):
            lua, g = self.button_session(2, 1, '4.1')
            lua.execute(f'MAP.modeparam={params};answer=MAP.buttonHire()')
            self.assertIsNone(g.answer, params)
            self.assertEqual((uirep.values(g.made), uirep.values(g.pushed)), ([], []))
            self.assertIn('UI_REPLAY_REFUSED what=MapMenu.buttonHire why=slot', self.refusals(g))
        for slot in (2, 3, 8):
            lua, g = self.button_session(slot, slot, '4.1')
            lua.execute("MAP.modeparam={'g_hire',make_id('100'),1};answer=MAP.buttonHire()")
            self.assertEqual((g.answer, len(uirep.values(g.pushed))), ('hired', 1))


class FixtureTests(unittest.TestCase):
    def test_the_md_fixture_has_its_cues(self):
        import xml.etree.ElementTree as ET
        doc = ET.parse(ROOT/'tools/dev/native_gate_ui_replay.xml')
        names = [c.get('name') for c in doc.iter('cue')]
        for name in ('MissionFixture', 'FixtureAccept', 'FixtureDecline', 'FixtureAborted', 'FixtureBriefingStarted', 'FixtureBriefingCancelled',
                     'FixtureBriefingButton', 'FixtureTrack', 'Talk', 'TalkSection', 'TalkFinished', 'Own', 'GuardEvent', 'MinHull', 'ConversationStart'):
            self.assertIn(name, names)

    @unittest.skipUnless(os.environ.get('X4LAN_MD_XSD') == '1', 'the stock md.xsd takes about two minutes to compile: X4LAN_MD_XSD=1')
    def test_the_md_fixture_is_valid_md(self):
        xsd = X4RE/'gamescripts/cats/08/libraries/md.xsd'
        if not xsd.exists():
            self.skipTest('x4-re md.xsd not at hand')
        from lxml import etree
        schema = etree.XMLSchema(etree.parse(str(xsd)))
        doc = etree.parse(str(ROOT/'tools/dev/native_gate_ui_replay.xml'))
        self.assertTrue(schema.validate(doc), schema.error_log)


class BriefingTextureTests(unittest.TestCase):
    """9 Dec 2026: every real briefing was refused ('texture'): the stock menu passes its widget render target's texture
    name (98 bytes in 9.00), the capture's cap was 48, and the tests used a name of 8 bytes."""

    def define(self, text, name):
        m = re.search(r'#define\s+' + name + r'\s+(\d+)u', text)
        self.assertIsNotNone(m, name)
        return int(m.group(1))

    def test_the_cap_takes_the_stock_menus_texture_and_fits_a_tick(self):
        types = (MISSIONS/'types.h').read_text(encoding='utf-8')
        cap = self.define(types, 'UIMIS_TEXTURE_MAX')
        ref = self.define(types, 'UIMIS_REF')
        fit = self.define((ENGINE/'presentation/ui/replay/ui_replay/types.h').read_text(encoding='utf-8'), 'UIREP_EVENT_FIT')
        self.assertGreaterEqual(cap, STOCK_BRIEFING_TEXTURE_LENGTH)
        self.assertLessEqual(1 + ref + 2 + cap, fit)   # kind, cue reference, flag, length byte, the name
        self.assertLessEqual(cap, 255)                 # one length byte

    def test_the_scripted_briefing_uses_a_texture_as_long_as_the_menus(self):
        core = (ROOT/'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        m = re.search(r"^K\.FIXTURE_TEXTURE='([^']*)'", core, re.M)
        self.assertIsNotNone(m)
        name = m.group(1).replace('\\\\', '\\')   # the Lua literal's escapes
        self.assertEqual(name, BRIEFING_FIXTURE_TEXTURE)
        self.assertEqual(len(name), STOCK_BRIEFING_TEXTURE_LENGTH)
        self.assertFalse(name.endswith('-rendertarget'))   # nothing renders it

    def test_other_clients_draw_the_picture_nowhere(self):
        m = re.search(r'static const char uimis_hidden_texture\[\]\s*=\s*"([^"]*)";', MISSIONS_H)
        self.assertIsNotNone(m)
        self.assertNotIn('-rendertarget', m.group(1))
        apply = (MISSIONS/'apply.h').read_text(encoding='utf-8')
        run = apply[apply.index('static int uimis_run('):]
        self.assertIn('uimis_briefing_texture(slot,mpp_local_slot(),data,texture)', code(run[:run.index('\n}\n')]))
        pick = apply[apply.index('static const char *uimis_briefing_texture('):]
        self.assertIn('if(slot!=own)', code(pick[:pick.index('\n}\n')]))


if __name__ == '__main__':
    unittest.main()
