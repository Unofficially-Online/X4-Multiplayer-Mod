"""Plan op guard (tools/dev/native_gate_bot_op_guard.lua) and its MD cue Guard (tools/dev/native_gate_bot_op_guard.xml).

Mocked: the op runs under LuaJIT with the mocked gate and exports of tests/test_mission_sweep.py; the MD is checked for its
form. None of it is evidence of the game's behaviour.
"""
import os
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

from mission_bot_harness import base

ROOT = Path(__file__).resolve().parents[1]
MD_PATH = ROOT / 'tools/dev/native_gate_bot_op_guard.xml'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent / 'x4-re'))


def client(plan, own=1):
    lua, g = base.lua_client()
    lua.execute('''
      session={slot_signal=function(k,name,value,extra)
        note('slot_signal:'..k..':'..name..':'..value..':'..table.concat(extra,','))
        return 'signalled' end}
      tools={gate=gate,C=C,env=env,own_slot=%d,session=session}
      by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
      function run(t) return tostring(by[t][1].call()) end
    ''' % (own, plan))
    return lua, g


class GuardOpTests(unittest.TestCase):
    def test_every_client_names_the_same_carriers_in_the_same_order(self):
        for own in (1, 2):
            lua, g = client("{{1,'guard','JIT-178','BDG-421'}}", own)
            self.assertTrue(lua.eval('by[1][1].canonical'))
            self.assertEqual(lua.eval('run(1)'), 'signalled codes=2')
            self.assertEqual(base.values(g.calls), ['slot_signal:1:x4lan_guard:1:2,JIT-178,BDG-421'])

    def test_what_is_no_code_or_too_much_is_refused_without_a_signal(self):
        many = ','.join("'AAA-%03d'" % i for i in range(13))
        lua, g = client("{{1,'guard'},{2,'guard','argon'},{3,'guard',%s}}" % many)
        self.assertEqual([lua.eval('run(%d)' % t) for t in (1, 2, 3)],
                         ['refused codes=0', 'refused code_invalid', 'refused codes=13'])
        self.assertEqual(base.values(g.calls), [])


class GuardMdTests(unittest.TestCase):
    def setUp(self):
        self.doc = ET.fromstring(MD_PATH.read_text(encoding='utf-8'))

    def test_the_games_own_patrol_sends_the_groups(self):
        self.assertEqual({cue.get('name') for cue in self.doc.iter('cue')}, {'Guard', 'Guard_End'})
        heard = self.doc.find('.//event_object_signalled')
        self.assertEqual((heard.get('object'), heard.get('param')), ('player.galaxy', "'x4lan_guard'"))
        order = self.doc.find('.//create_order')
        self.assertEqual((order.get('id'), order.get('object')), ("'Patrol'", '$One'))
        given = {one.get('name'): one.get('value') for one in order.iter('param')}
        self.assertEqual(given, {'space': '$One.sector', 'organizesubordinates': 'true', 'defences_maxgatedistance': '1'})

    def test_x4s_order_has_these_params(self):
        patrol = X4RE / 'gamescripts/cats/08/aiscripts/order.fight.patrol.xml'
        if not patrol.exists():
            self.skipTest('x4-re scripts not at hand')
        doc = ET.parse(patrol)
        self.assertEqual(doc.find('.//order').get('id'), 'Patrol')
        known = {one.get('name') for one in doc.iter('param')}
        self.assertTrue({one.get('name') for one in self.doc.find('.//create_order').iter('param')} <= known)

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
