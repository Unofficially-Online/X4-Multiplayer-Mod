"""Plan ops crystal and crystal_shoot (tools/dev/native_gate_bot_op_crystal.lua) and their MD cues
(tools/dev/native_gate_bot_op_crystal.xml).

Mocked: the ops run under LuaJIT with the mocked gate and exports of tests/test_mission_sweep.py; the MD is checked for its
form. None of it is evidence of the game's behaviour.
"""
import os
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

from mission_bot_harness import base

ROOT = Path(__file__).resolve().parents[1]
MD_PATH = ROOT / 'tools/dev/native_gate_bot_op_crystal.xml'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent / 'x4-re'))


def client(plan, own=1, ship=True):
    """One client with a plan; AT is where the crystal is in the ship's frame, THERE says that X4 has it."""
    lua, g = base.lua_client()
    lua.execute('''
      AT,THERE,HEARD={x=0,y=0,z=400},true,{}
      local function shown(param)
        local names={}
        for name in pairs(param) do names[#names+1]=name end
        table.sort(names)
        for n,name in ipairs(names) do names[n]=name..'='..tostring(name=='ship' and ids[param[name]] or param[name]) end
        return table.concat(names,',')
      end
      local env2=setmetatable({
        AddUITriggeredEvent=function(screen,control,param) note('ui:'..screen..':'..control..':'..shown(param)) end,
        RegisterEvent=function(name,heard) HEARD[name]=heard end,
        ConvertIDTo64Bit=function(object) return object..'ULL' end,
        ConvertStringTo64Bit=function(id) return id end,
        ConvertStringToLuaID=function(id) return id end},{__index=env})
      local gate2=setmetatable({
        pilot_aim_script=function(on,x,y,z,fire) note(string.format('aim:%%d:%%.0f/%%.0f/%%.0f:%%d',on,x,y,z,fire)) return 1 end,
        pilot_stock_inject=function(kind,n,value) note('inject:'..kind..':'..n..':'..value) return 1 end},{__index=gate})
      local C2={IsComponentOperational=function() return THERE end,GetPlayerOccupiedShipID=function() return 1001 end,
        GetPositionalOffset=function() return AT end}
      SPEED=0
      X4LAN_UI_REPLAY_CORE.hand_at=function(t,saved)
        t.hand=t.hand or {}
        t.hand.speed=SPEED
        note('hand:'..saved..':'..t.saved_id()..':'..t.own_slot) return 'there through' end
      tools={gate=gate2,C=C2,env=env2,own_slot=%d,slot_lua=function(s)
        if not %s then error('slot ship unresolved') end return make_id(tostring(s+1000)) end}
      by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
      function run(t) return tostring(by[t][1].call()) end
    ''' % (own, 'true' if ship else 'false', plan))
    return lua, g


class CrystalOpTests(unittest.TestCase):
    def test_every_client_raises_the_same_events(self):
        plan = "{{1,'crystal','mark',1},{2,'crystal','bring',2,300,50,-500},{3,'crystal','look',2,8000},{4,'crystal','face',1}}"
        for own in (1, 2):
            lua, g = client(plan, own)
            self.assertTrue(all(lua.eval('by[%d][1].canonical' % t) for t in (1, 2, 3, 4)))
            self.assertEqual([lua.eval('run(%d)' % t) for t in (1, 2, 3, 4)],
                             ['lua mark slot=1', 'lua bring slot=2', 'lua look slot=2', 'lua face slot=1'])
            self.assertEqual(base.values(g.calls), [
                'ui:X4LAN_BotCrystal:Mark:away=400,keep=1,m=30000,ship=1001,slot=1',
                'ui:X4LAN_BotCrystal:Bring:ship=1002,slot=2,x=300,y=50,z=-500',
                'ui:X4LAN_BotCrystal:Look:m=8000,ship=1002,slot=2',
                'ui:X4LAN_BotCrystal:Mark:away=300,keep=0,m=6000,ship=1001,slot=1'])

    def test_what_is_wrong_is_refused_without_an_event(self):
        lua, g = client("{{1,'crystal','mine',1},{2,'crystal','mark'},{3,'crystal','mark',9},{4,'crystal','mark',1,'far'}}")
        self.assertEqual([lua.eval('run(%d)' % t) for t in (1, 2, 3, 4)],
                         ['refused unknown_kind_mine', 'refused slot_invalid', 'refused slot_invalid', 'refused m_invalid'])
        self.assertEqual(base.values(g.calls), [])
        lua, g = client("{{1,'crystal','mark',1}}", ship=False)
        self.assertEqual(lua.eval('run(1)'), 'refused no_ship')
        self.assertEqual(base.values(g.calls), [])

    def test_the_guns_are_held_at_the_own_slots_crystal_until_it_is_gone(self):
        lua, g = client("{{1,'crystal','look',2},{2,'crystal_shoot'}}", own=2)
        self.assertTrue(lua.eval('by[2][1].scoped'))
        self.assertFalse(lua.eval('by[2][1].canonical'))
        self.assertEqual(lua.eval('run(2)'), 'on none')
        lua.eval('run(1)')
        lua.execute("HEARD['X4LAN_BotCrystal.Found1'](nil,'77');HEARD['X4LAN_BotCrystal.Found2'](nil,'88');calls={}")
        # what hand_at calls 'there' is no end here
        self.assertEqual(lua.eval('run(2)'), 'on fires=1 off=0.00 crystal=88 at through')
        self.assertEqual(base.values(g.calls), ['hand:crystal:88:2', 'aim:1:0/0/400:1'])
        lua.execute('AT={x=400,y=0,z=10};calls={}')
        self.assertTrue(lua.eval('run(2)').startswith('on fires=0 off=1.55'))
        self.assertEqual(base.values(g.calls), ['hand:crystal:88:2', 'aim:0:0/0/1000:0'])
        lua.execute('THERE=false;calls={}')
        self.assertEqual(lua.eval('run(2)'), 'there gone shots=1 crystal=88')
        self.assertEqual(base.values(g.calls), ['aim:0:0/0/1000:0', 'inject:range:1:0', 'inject:range:2:0'])
        self.assertEqual(lua.eval('run(2)'), 'on none')


    def test_the_ship_goes_near_and_stands_there(self):
        lua, g = client("{{1,'crystal','look',1},{2,'crystal_shoot'}}")
        lua.eval('run(1)')
        lua.execute("HEARD['X4LAN_BotCrystal.Found1'](nil,'77');AT={x=0,y=0,z=4000};calls={}")
        self.assertTrue(lua.eval('run(2)').startswith('on fires=0'))   # too far to shoot
        self.assertEqual(base.values(g.calls), ['hand:crystal:77:1', 'inject:state:13:1', 'aim:0:0/0/1000:0'])
        lua.execute('SPEED=150;calls={}')
        lua.eval('run(2)')
        self.assertEqual(base.values(g.calls)[1], 'inject:state:13:0')
        lua.execute('AT={x=0,y=0,z=650};calls={}')
        self.assertTrue(lua.eval('run(2)').startswith('on fires=1'))
        self.assertEqual(base.values(g.calls)[1], 'inject:state:14:1')
        lua.execute('THERE=false;calls={}')
        self.assertTrue(lua.eval('run(2)').startswith('there gone shots=1'))
        self.assertEqual(base.values(g.calls)[0], 'inject:state:14:0')
        # beside it the ship brakes, and at rest it holds no key
        self.assertEqual([lua.eval('tostring(X4LAN_BOT_CRYSTAL.key(4000,1.5,%d))' % v) for v in (100, 0)], ['14', 'nil'])


class CrystalMdTests(unittest.TestCase):
    def setUp(self):
        self.doc = ET.fromstring(MD_PATH.read_text(encoding='utf-8'))
        self.cues = {cue.get('name'): cue for cue in self.doc.iter('cue')}

    def test_the_cues_hear_what_the_op_raises(self):
        self.assertEqual(set(self.cues), {'Kept', 'Mark', 'Bring', 'Look'})
        for name in ('Mark', 'Bring', 'Look'):
            heard = self.cues[name].find('conditions/event_ui_triggered')
            self.assertEqual((heard.get('screen'), heard.get('control')), ("'X4LAN_BotCrystal'", "'%s'" % name))
            self.assertEqual(self.cues[name].get('instantiate'), 'true')

    def test_a_ship_is_brought_without_a_look_at_the_rocks(self):
        # the PCs may have other crystals by then, and must put it to the same place
        bring = self.cues['Bring']
        self.assertEqual([one.tag for one in bring.iter() if one.tag.startswith('find_') or one.tag == 'include_actions'], [])
        self.assertIsNotNone(bring.find('.//warp'))

    def test_only_mark_keeps_the_place_for_bring(self):
        # 'face' is for a sector with an owner, where one PC alone finds a crystal: a place kept there would part the ships
        kept = [one for one in self.cues['Mark'].iter('do_if') if one.get('value') == 'event.param3.$keep']
        self.assertEqual(len(kept), 1)
        writes = [one for one in self.cues['Mark'].iter('set_value') if one.get('name').startswith('Kept.')]
        self.assertEqual([one for one in kept[0].iter('set_value')], writes)
        self.assertEqual(len(writes), 4)

    def test_a_look_changes_nothing(self):
        may = {'set_value', 'do_if', 'do_all', 'do_else', 'include_actions', 'raise_lua_event', 'debug_text', 'actions'}
        self.assertLessEqual({one.tag for one in self.cues['Look'].find('actions').iter()}, may)

    def test_the_gate_lets_these_two_find_what_one_pc_has(self):
        told = (ROOT / 'src/native/rust/engine/perf/sector_owner/told.rs').read_text(encoding='utf-8')
        script = self.doc.get('name')
        for name, cue in self.cues.items():
            finds = any(one.get('ref') == 'X4LAN_CrystalsNear' for one in cue.iter('include_actions'))
            self.assertEqual('b"%s.%s"' % (script, name) in told, finds, name)

    def test_a_ship_is_put_to_whole_tens_of_metres(self):
        # the PCs' crystals may be apart by a last bit
        rounded = {one.get('name') for one in self.cues['Mark'].iter('set_value') if one.get('exact', '').endswith(' / 10m)i * 10m')}
        self.assertEqual(rounded, {'$X', '$Y', '$Z'})
        for name, of in (('Mark', ''), ('Bring', 'Kept.')):
            place = self.cues[name].find('.//warp/position')
            self.assertEqual([place.get(axis).split(' ')[0] for axis in 'xyz'], [of + '$X', of + '$Y', of + '$Z'])

    def test_no_dice_are_thrown(self):
        text = MD_PATH.read_text(encoding='utf-8')
        for word in ('safepos', '.random', 'chance=', 'min="', 'weight='):
            self.assertNotIn(word, text)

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
