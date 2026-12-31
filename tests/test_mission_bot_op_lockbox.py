"""Plan op lockbox (tools/dev/native_gate_bot_op_lockbox.lua) and its MD cue Lockbox
(tools/dev/native_gate_bot_op_lockbox.xml).

Mocked: the op runs under LuaJIT with the mocked gate and exports of tests/test_mission_sweep.py; the MD is checked for its
form. None of it is evidence of the game's behaviour.
"""
import os
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

from mission_bot_harness import base

ROOT = Path(__file__).resolve().parents[1]
MD_PATH = ROOT / 'tools/dev/native_gate_bot_op_lockbox.xml'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent / 'x4-re'))


def client(plan, own=1, ship=True):
    lua, g = base.lua_client()
    lua.execute('''
      session={slot_signal=function(k,name,value,extra)
        note('slot_signal:'..k..':'..name..':'..value..':'..tostring(ids[extra[1]])..':'..table.concat(extra,',',2))
        return 'signalled' end}
      tools={gate=gate,C=C,env=env,own_slot=%d,session=session,slot_lua=function(s)
        if not %s then error('slot ship unresolved') end return make_id(tostring(s+1000)) end}
      by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
      function run(t) return tostring(by[t][1].call()) end
    ''' % (own, 'true' if ship else 'false', plan))
    return lua, g


class LockboxOpTests(unittest.TestCase):
    def test_every_client_names_the_same_ships_in_the_same_order(self):
        for own in (1, 2):
            lua, g = client("{{1,'lockbox','JIT-178','BDG-421'}}", own)
            self.assertTrue(lua.eval('by[1][1].canonical'))
            self.assertEqual(lua.eval('run(1)'), 'signalled codes=2')
            self.assertEqual(base.values(g.calls), ['slot_signal:1:x4lan_lockbox:1:1001:2,JIT-178,BDG-421'])

    def test_what_is_no_code_or_too_much_is_refused_without_a_signal(self):
        many = ','.join("'AAA-%03d'" % i for i in range(13))
        lua, g = client("{{1,'lockbox'},{2,'lockbox','argon'},{3,'lockbox',%s}}" % many)
        self.assertEqual([lua.eval('run(%d)' % t) for t in (1, 2, 3)],
                         ['refused codes=0', 'refused code_invalid', 'refused codes=13'])
        self.assertEqual(base.values(g.calls), [])

    def test_without_a_ship_nothing_is_sent(self):
        lua, g = client("{{1,'lockbox','JIT-178'}}", ship=False)
        self.assertEqual(lua.eval('run(1)'), 'refused no_ship')
        self.assertEqual(base.values(g.calls), [])


class LockboxMdTests(unittest.TestCase):
    def setUp(self):
        self.doc = ET.fromstring(MD_PATH.read_text(encoding='utf-8'))

    def test_the_games_own_order_opens_a_box_of_its_own(self):
        self.assertEqual({cue.get('name') for cue in self.doc.iter('cue')}, {'Lockbox', 'Lockbox_End'})
        heard = self.doc.find('.//event_object_signalled')
        self.assertEqual((heard.get('object'), heard.get('param')), ('player.galaxy', "'x4lan_lockbox'"))
        order = self.doc.find('.//create_order')
        self.assertEqual((order.get('id'), order.get('object')), ("'CollectLockbox'", '$One'))
        self.assertEqual([(one.get('name'), one.get('value')) for one in order.iter('param')], [('target', '$Box')])
        self.assertEqual(self.doc.find('.//set_drop_object').get('object'), '$Box')

    def test_the_list_in_the_box_has_money_and_wares(self):
        drops = X4RE / 'gamelibs/cats/08/libraries/drops.xml'
        if not drops.exists():
            self.skipTest('x4-re drops not at hand')
        name = self.doc.find('.//set_drop_object').get('drop').strip("'")
        lot = next(one for one in ET.parse(drops).iter('droplist') if one.get('id') == name)
        self.assertTrue(list(lot.iter('money')))
        self.assertTrue(list(lot.iter('wares')))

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
