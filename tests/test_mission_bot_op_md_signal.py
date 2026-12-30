"""Plan op md_signal (tools/dev/native_gate_bot_op_md_signal.lua, MD tools/dev/native_gate_bot_op_md_signal.xml): a
whitelisted stock MD cue signalled inside the scope of the player under test. Mocked: LuaJIT with the mocked gate and
exports of tests/test_mission_sweep.py (tests/mission_bot_harness.py); the MD is checked for its form and its whitelist,
not run. None of it is evidence of the game's behaviour."""
import os
from pathlib import Path
import re
import unittest
import xml.etree.ElementTree as ET

from mission_bot_harness import base

ROOT = Path(__file__).resolve().parents[1]
MD = ROOT / 'tools/dev/native_gate_bot_op_md_signal.xml'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent / 'x4-re'))


def compile_plan(plan, own=2):
    """K.script with the op's file loaded (lua_client loads every native_gate_bot_*.lua) and a mocked slot_signal."""
    lua, g = base.lua_client()
    lua.execute('''
      session={slot_signal=function(k,name,value,extra)
        local parts={}
        for i=1,#extra do parts[#parts+1]=tostring(ids[extra[i]] or extra[i]) end
        note('slot_signal:'..k..':'..name..':'..value..':'..table.concat(parts,'/'))
        return 'signalled' end}
      tools={gate=gate,C=C,env=env,own_slot=%d,session=session,
        slot_lua=function(s) if s==9 then error('slot ship unresolved') end return make_id(tostring(s+1000)) end}
      by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
      function run(t) local out={};for _,e in ipairs(by[t] or {}) do out[#out+1]=tostring(e.call()) end;return table.concat(out,'|') end
    ''' % (own, plan))
    return lua, g


class OpTests(unittest.TestCase):
    def test_md_signal_is_canonical_and_signals_in_the_slots_scope(self):
        lua, g = compile_plan("{{1,'md_signal','subscribe',2,'ANTIGONE_GUILD'},{2,'md_signal','embassy',1}}")
        self.assertTrue(lua.eval('by[1][1].canonical'))
        self.assertIsNone(lua.eval('by[1][1].scoped'))
        self.assertEqual(lua.eval('run(1)'), 'signalled md_signal subscribe:ANTIGONE_GUILD slot=2')
        self.assertEqual(lua.eval('run(2)'), 'signalled md_signal embassy slot=1')
        self.assertEqual(base.values(g.calls), ['slot_signal:2:x4lan_md_signal:2:subscribe/1002/ANTIGONE_GUILD',
                                                'slot_signal:1:x4lan_md_signal:1:embassy/1001'])

    def test_the_same_plan_signals_the_same_on_every_client(self):
        # canonical: what the op sends does not depend on whose client runs it
        sent = []
        for own in (1, 2):
            lua, g = compile_plan("{{1,'md_signal','coverage',2,'antigone',4,30}}", own=own)
            lua.eval('run(1)')
            sent.append(base.values(g.calls))
        self.assertEqual(sent[0], sent[1])
        self.assertEqual(sent[0], ['slot_signal:2:x4lan_md_signal:2:coverage/1002/antigone/4/30'])

    def test_names_and_arguments_outside_the_whitelist_are_refused_without_a_signal(self):
        lua, g = compile_plan("{{1,'md_signal','Ch7_Force',2},{2,'md_signal','subscribe',2,'NOBODY'},"
                              "{3,'md_signal','tutorial',1,'stations_operations'},{4,'md_signal','distress',1,{}}}")
        self.assertEqual(lua.eval('run(1)'), 'refused unknown=Ch7_Force')
        self.assertEqual(lua.eval('run(2)'), 'refused subscribe=NOBODY')
        self.assertEqual(lua.eval('run(3)'), 'refused tutorial=stations_operations')
        self.assertEqual(lua.eval('run(4)'), 'refused arg1=table')
        self.assertEqual(base.values(g.calls), [])

    def test_a_slot_without_a_ship_sends_0_and_the_real_slot_signal_scopes_slot_2(self):
        lua, g = compile_plan("{{1,'md_signal','leaks',9}}")
        self.assertEqual(lua.eval('run(1)'), 'signalled md_signal leaks slot=9')
        self.assertEqual(base.values(g.calls), ['slot_signal:9:x4lan_md_signal:9:leaks/0'])
        # through the core's own S.slot_signal: the scope and the generation open around the galaxy signal
        lua, g = base.lua_client()
        lua.execute('''
          env.SignalObject=function(o,name,a,b)
            note('signal:'..tostring(ids[o] or o)..':'..name..':'..tostring(a)..':'..tostring(b[1])..'/'..tostring(ids[b[2]]))
          end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            mpp=true,galaxy=function() return 'galaxy' end})
          by=X4LAN_UI_REPLAY_CORE.script({{1,'md_signal','showcase16',2}},0,
            {session=S,slot_lua=function(s) return make_id(tostring(s+1000)) end})
          result=by[1][1].call()''')
        self.assertEqual(lua.eval('result'), 'signalled md_signal showcase16 slot=2')
        self.assertEqual(base.values(g.calls), ['scope:2', 'bypass:1', 'generate:2',
                                                'signal:galaxy:x4lan_md_signal:2:showcase16/1002',
                                                'generate:0', 'bypass:0', 'unscope:2'])

    def test_a_tutorial_is_slot_1s_only(self):
        # md.Tutorial_<NAME>.Tutorial is a static cue: signalled for slot 2 only its first actions would be slot 2's,
        # its steps, aborts and mission would follow player 1. Refused before any signal until a claim exists.
        lua, g = compile_plan("{{1,'md_signal','tutorial',2,'flight'},{2,'md_signal','tutorial',1,'flight'}}")
        self.assertEqual(lua.eval('run(1)'), 'refused tutorial slot=2: claim the offer first')
        self.assertEqual(base.values(g.calls), [])
        self.assertEqual(lua.eval('run(2)'), 'signalled md_signal tutorial:flight slot=1')
        self.assertEqual(base.values(g.calls), ['slot_signal:1:x4lan_md_signal:1:tutorial/1001/flight'])

    def test_every_entry_names_what_its_cue_is(self):
        lua, g = base.lua_client()
        kinds = {}
        for name in ('subscribe', 'tutorial', 'showcase16', 'embassy', 'embassy_wares', 'sod_gate', 'leaks', 'coverage', 'distress', 'xenon_carrier'):
            kinds[name] = lua.eval("X4LAN_MISSION_BOT.MD_SIGNAL.names['%s'].kind" % name)
        self.assertEqual(kinds, {'subscribe': 'instance', 'tutorial': 'static', 'showcase16': 'instance',
                                 'embassy': 'static', 'embassy_wares': 'static', 'sod_gate': 'static', 'leaks': 'instance',
                                 'coverage': 'library', 'distress': 'library', 'xenon_carrier': 'visit'})

    def test_without_a_session_nothing_is_signalled(self):
        lua, g = base.lua_client()
        lua.execute("by=X4LAN_UI_REPLAY_CORE.script({{1,'md_signal','embassy',1}},0,{})")
        self.assertEqual(lua.eval('by[1][1].call()'), 'no_session')


class MdTests(unittest.TestCase):
    def setUp(self):
        self.text = MD.read_text(encoding='utf-8')
        self.doc = ET.fromstring(self.text)

    def test_the_md_is_well_formed_and_listens_for_the_ops_signal(self):
        self.assertEqual(self.doc.get('name'), 'X4LAN_BotMdSignal')
        cues = {cue.get('name'): cue for cue in self.doc.iter('cue')}
        for name in ('MdSignal', 'MdSignal_Coverage', 'MdSignal_Coverage_Ref', 'MdSignal_Distress',
                     'MdSignal_Distress_Ref', 'MdSignal_Report', 'MdSignal_Limit'):
            self.assertIn(name, cues)
        heard = cues['MdSignal'].find('conditions/event_object_signalled')
        self.assertEqual(heard.get('object'), 'player.galaxy')
        self.assertEqual(heard.get('param'), "'x4lan_md_signal'")
        self.assertEqual(cues['MdSignal_Coverage_Ref'].get('ref'), 'md.GM_AchieveCoverage.Start')
        self.assertEqual(cues['MdSignal_Distress_Ref'].get('ref'), 'md.WE_Distress_Call.Start')
        # the coverage rows have the gm_force shapes the sweep reads (mission_sweep.py GM_ROW / GM_END)
        self.assertIn("MT_GM result=generated gen=GM_AchieveCoverage variant=1 slot=%s player=%s", self.text)
        self.assertIn("MT_GM_END gen=GM_AchieveCoverage variant=1 slot=%s player=%s value=%s", self.text)

    def test_the_lua_whitelist_is_the_mds(self):
        lua, g = base.lua_client()
        names = set(lua.eval('X4LAN_MISSION_BOT.MD_SIGNAL.names').keys())
        branches = set(re.findall(r"\$Name == '(\w+)'\">", self.text))
        self.assertEqual(names, branches)
        groups = set(lua.eval('X4LAN_MISSION_BOT.MD_SIGNAL.guild_groups').keys())
        self.assertEqual(groups, set(re.findall(r"\['(\w+)', @?md\.X4Ep1_\w+\.\1_Debug_Subscribe\]", self.text)))
        tutorials = set(lua.eval('X4LAN_MISSION_BOT.MD_SIGNAL.tutorials').keys())
        self.assertEqual(tutorials, set(re.findall(r"\['(\w+)', md\.Tutorial_\1\.Tutorial\]", self.text)))
        self.assertNotIn('stations_operations', tutorials)   # its Trigger is disabled in 9.00

    def branch(self, condition):
        # the do_if / do_elseif of MdSignal's actions with exactly this condition
        for element in self.doc.iter():
            if element.tag in ('do_if', 'do_elseif') and element.get('value') == condition:
                return element
        self.fail('no branch ' + condition)

    def test_a_tutorial_for_another_slot_is_refused_in_the_md_too(self):
        refused = self.branch("$Name == 'tutorial' and $Slot != 1")
        self.assertEqual(refused.find("set_value[@name='$Result']").get('exact'), "'slot1_only'")
        self.assertIsNone(refused.find("set_value[@name='$Cue']"))
        # the refusal comes before the branch that names the cues, and the signal block skips a refused entry
        actions = list(self.doc.find('cues/cue/actions'))
        signalling = self.branch("$Name == 'tutorial'")
        self.assertLess(actions.index(refused), actions.index(signalling))
        self.assertIsNotNone(self.branch("$Name != 'coverage' and $Name != 'distress' and $Result == 'unknown_name'"))

    def test_the_carriers_visit_moves_the_ship_and_signals_no_cue(self):
        visit = self.branch("$Name == 'xenon_carrier'")
        self.assertEqual(visit.find('find_ship').get('owner'), 'faction.xenon')
        self.assertEqual(visit.find('.//warp').get('zone'), '$Carrier.zone')
        self.assertIsNone(visit.find(".//set_value[@name='$Cue']"))
        results = [text for value in visit.findall(".//set_value[@name='$Result']") for text in re.findall(r"'(\w+)'", value.get('exact'))]
        self.assertEqual(sorted(results), ['no_carrier', 'no_ship', 'slot1_only', 'visited'])   # none leaves the signal block open
        source = X4RE / 'gamescripts/resolved/base/md/cpu_ship_manager.xml'
        if source.exists():   # the ship the stock script makes is the one that is looked for
            spawn = [cue for cue in ET.parse(source).iter('cue') if cue.get('name') == 'Initial_CPU_Ship_Spawn'][0]
            self.assertEqual(spawn.find('.//create_ship').get('macro'), visit.find('find_ship').get('macro'))
        lua, g = compile_plan("{{1,'md_signal','xenon_carrier',1},{2,'md_signal','xenon_carrier',2}}")
        self.assertEqual(lua.eval('run(1)'), 'signalled md_signal xenon_carrier slot=1')
        self.assertTrue(lua.eval('run(2)').startswith('refused xenon_carrier slot=2'))
        self.assertEqual(base.values(g.calls), ['slot_signal:1:x4lan_md_signal:1:xenon_carrier/1001'])

    def test_embassy_for_another_slot_is_coop_only(self):
        refused = self.branch("$Name == 'embassy' and $Slot != 1 and @$Ship.owner.id != 'player'")
        self.assertEqual(refused.find("set_value[@name='$Result']").get('exact'), "'coop_only'")
        self.assertIsNone(refused.find("set_value[@name='$Cue']"))

    def test_the_embassys_wares_are_player_1s_company(self):
        refused = self.branch("$Name == 'embassy_wares' and $Slot != 1")
        self.assertEqual(refused.find("set_value[@name='$Result']").get('exact'), "'slot1_only'")
        self.assertIsNone(refused.find("set_value[@name='$Cue']"))
        lua, g = compile_plan("{{1,'md_signal','embassy_wares',1},{2,'md_signal','embassy_wares',2}}")
        self.assertEqual(lua.eval('run(1)'), 'signalled md_signal embassy_wares slot=1')
        self.assertTrue(lua.eval('run(2)').startswith('refused embassy_wares slot=2'))

    def test_coverage_switches_the_stock_offers_off_as_gm_force_does(self):
        coverage = self.branch("$Name == 'coverage'")
        # through GmForce's own take (md.X4LAN_UiReplay.GmForceState counts the holds), so the last end restores them
        self.assertIsNone(coverage.find(".//set_value[@name='md.GenericMissions.Manager.$Disabled']"))
        self.assertIsNotNone(coverage.find(".//include_actions[@ref='md.X4LAN_UiReplay.X4LAN_GmForceTake']"))
        self.assertIsNotNone(coverage.find(".//signal_cue[@cue='md.GenericMissions.RemoveAllOffers']"))
        # the ref waits until RemoveAllOffers ran (GmForce_Begin's 1 s), so that it does not remove the new offer
        ref_parent = [cue for cue in self.doc.iter('cue') if cue.get('name') == 'MdSignal_Coverage'][0]
        self.assertEqual(ref_parent.find('delay').get('exact'), '1s')
        # the station of the client faction first, any non-hostile station only when it has none
        searches = coverage.findall('.//find_station')
        self.assertEqual(len(searches), 2)
        self.assertEqual(searches[0].find('match').get('owner'), '$Faction')

    def test_the_static_and_instantiating_cues_are_what_the_stock_md_says(self):
        # stock MD (x4-re gamescripts/resolved): an instantiating cue's new instance is claimed for the slot, a static
        # cue runs as the slot's in its first actions only (the op's OWNERSHIP notes)
        md_root = X4RE / 'gamescripts/resolved'
        cues = {'subscribe': ('base/md/x4ep1_trade_subscriptions.xml', 'ANTIGONE_GUILD_Debug_Subscribe', True),
                'showcase16': ('base/md/showcases.xml', 'SC16_InteriorMission', True),
                'leaks': ('base/md/signal_leaks.xml', 'TriggerPopulation', True),
                'tutorial': ('base/md/tutorial_flight.xml', 'Tutorial', False),
                'embassy': ('base/md/diplomacy.xml', 'Debug_UnlockEmbassy', False),
                'embassy_wares': ('base/md/diplomacy.xml', 'Debug_CheatAllDiplomacyResources', False),
                'sod_gate': ('ego_dlc_boron/md/story_boron.xml', 'SoDGate', False)}
        for name, (path, cue_name, instantiating) in cues.items():
            source = md_root / path
            if not source.exists():
                self.skipTest('x4-re stock MD not at hand: ' + path)
            found = [cue for cue in ET.parse(source).iter('cue') if cue.get('name') == cue_name]
            self.assertEqual(len(found), 1, name)
            self.assertEqual(found[0].get('instantiate') == 'true', instantiating, name)

    def test_no_force_or_fill_cue_is_signalled(self):
        # ways in only: no chapter force cue, no embassy fill (it sets $SkipTutorials)
        self.assertIsNone(re.search(r'md\.[\w.]*(_Force|Debug_Fill|UnlockAndFill)\b', self.text))

    @unittest.skipUnless(os.environ.get('X4LAN_MD_XSD') == '1', 'the stock md.xsd takes about two minutes to compile: X4LAN_MD_XSD=1')
    def test_the_md_is_valid_md(self):
        xsd = X4RE / 'gamescripts/cats/08/libraries/md.xsd'
        if not xsd.exists():
            self.skipTest('x4-re md.xsd not at hand')
        from lxml import etree
        schema = etree.XMLSchema(etree.parse(str(xsd)))
        doc = etree.parse(str(MD))
        self.assertTrue(schema.validate(doc), schema.error_log)


if __name__ == '__main__':
    unittest.main()
