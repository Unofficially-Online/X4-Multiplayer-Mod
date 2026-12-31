"""Plan op pockets (tools/dev/native_gate_bot_op_pockets.lua) and its MD cue Pockets
(tools/dev/native_gate_bot_op_pockets.xml).

Mocked: the op runs under LuaJIT with the mocked gate and exports of tests/test_mission_sweep.py; the MD is checked for its
form. None of it is evidence of the game's behaviour.
"""
import os
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

from mission_bot_harness import base

ROOT = Path(__file__).resolve().parents[1]
MD_PATH = ROOT / 'tools/dev/native_gate_bot_op_pockets.xml'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent / 'x4-re'))


def client(plan, own=1, ship=True):
    lua, g = base.lua_client()
    lua.execute('''
      session={slot_signal=function(k,name,value,extra)
        note('slot_signal:'..k..':'..name..':'..value..':'..extra[1]..':'..tostring(ids[extra[2]]))
        return 'signalled' end}
      tools={gate=gate,C=C,env=env,own_slot=%d,session=session,slot_lua=function(s)
        if not %s then error('slot ship unresolved') end return make_id(tostring(s+1000)) end}
      by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
      function run(t) return tostring(by[t][1].call()) end
    ''' % (own, 'true' if ship else 'false', plan))
    return lua, g


class PocketsOpTests(unittest.TestCase):
    def test_every_client_sends_the_same_with_the_first_players_ship(self):
        for own in (1, 2):
            lua, g = client("{{1,'pockets','argon'}}", own)
            self.assertTrue(lua.eval('by[1][1].canonical'))
            self.assertEqual(lua.eval('run(1)'), 'signalled argon')
            self.assertEqual(base.values(g.calls), ['slot_signal:1:x4lan_pockets:1:argon:1001'])

    def test_a_faction_that_is_none_is_refused_without_a_signal(self):
        lua, g = client("{{1,'pockets','player'},{2,'pockets','Argon!'},{3,'pockets'}}")
        self.assertEqual([lua.eval('run(%d)' % t) for t in (1, 2, 3)],
                         ['refused faction_is_a_player', 'refused faction_invalid', 'refused faction_invalid'])
        self.assertEqual(base.values(g.calls), [])

    def test_without_a_ship_nothing_is_sent(self):
        lua, g = client("{{1,'pockets','argon'}}", ship=False)
        self.assertEqual(lua.eval('run(1)'), 'refused no_ship')
        self.assertEqual(base.values(g.calls), [])


class PocketsMdTests(unittest.TestCase):
    def setUp(self):
        self.doc = ET.fromstring(MD_PATH.read_text(encoding='utf-8'))
        self.cues = {cue.get('name'): cue for cue in self.doc.iter('cue')}

    def test_who_is_told_to_halt_is_let_go(self):
        self.assertEqual(set(self.cues), {'Pockets', 'Pockets_LetGo'})
        heard = self.cues['Pockets'].find('conditions/event_object_signalled')
        self.assertEqual((heard.get('object'), heard.get('param')), ('player.galaxy', "'x4lan_pockets'"))
        halt, go = (one for one in self.doc.iter('signal_objects'))
        self.assertEqual((halt.get('param'), halt.get('param2'), halt.get('param3')),
                         ("'halt'", '$One', "'policehalt'"))
        self.assertEqual((go.get('param'), go.get('param2')), ("'proceed'", '$One'))

    def test_nobody_is_taken_by_their_place_in_the_list(self):
        found = list(self.doc.iter('find_ship_by_true_owner'))
        self.assertEqual(len(found), 1)
        self.assertEqual(found[0].get('multiple'), 'true')
        self.assertIsNone(found[0].get('sortlimit'))

    def test_the_ware_is_one_the_police_forbids(self):
        wares = X4RE / 'gamelibs/cats/08/libraries/wares.xml'
        if not wares.exists():
            self.skipTest('x4-re wares not at hand')
        given = self.doc.find('.//add_inventory').get('ware').removeprefix('ware.')
        ware = next(one for one in ET.parse(wares).iter('ware') if one.get('id') == given)
        forbids = next((one.get('illegal') for one in ware.iter() if one.get('illegal')), '')
        self.assertTrue({'argon', 'antigone', 'paranid'} <= set(forbids.split()), forbids)

    @unittest.skipUnless(os.environ.get('X4LAN_MD_XSD') == '1', 'the stock md.xsd takes about two minutes to compile: X4LAN_MD_XSD=1')
    def test_the_md_is_valid_md(self):
        xsd = X4RE / 'gamescripts/cats/08/libraries/md.xsd'
        if not xsd.exists():
            self.skipTest('x4-re md.xsd not at hand')
        from lxml import etree
        schema = etree.XMLSchema(etree.parse(str(xsd)))
        doc = etree.parse(str(MD_PATH))
        self.assertTrue(schema.validate(doc), schema.error_log)


if __name__ == '__main__':
    unittest.main()
