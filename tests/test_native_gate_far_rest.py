"""Far ships at rest (native_gate_far_rest, a prototype that is off unless named): tools/dev/native_gate_far_rest_idle.xml
(aiscripts/move.idle.xml), native_gate_far_rest_trader.xml (aiscripts/trade.find.free.xml), their switch
native_gate_far_rest.xml and the probe's ticklog.far_rest. Read only: the diffs' form, the probe's function alone in a Lua,
and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) the diffs applied to the stock scripts by the gamestarts diff
reader. Not evidence of a ship at rest (a game is)."""
import os
import re
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCHES = {'aiscripts/move.idle.xml': 'native_gate_far_rest_idle.xml', 'aiscripts/trade.find.free.xml': 'native_gate_far_rest_trader.xml'}
#: actions a saved script's place (label and index) counts: none may come or go
PLACES = ('wait', 'move_to', 'run_script', 'label', 'resume')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')


def ops(name):
    root = ET.parse(DEV / name).getroot()
    assert root.tag == 'diff'
    return list(root)


class Form(unittest.TestCase):
    def test_each_is_its_stock_scripts_only_patch(self):
        for stock, patch in PATCHES.items():
            self.assertEqual(defaults.MD_PATCHES[stock], patch)
            self.assertEqual(list(defaults.MD_PATCHES.values()).count(patch), 1)
        self.assertIn('md/native_gate_far_rest.xml', defaults.MD_FILES)

    def test_no_wait_move_or_called_script_comes_or_goes(self):
        for patch in PATCHES.values():
            for op in ops(patch):
                self.assertIn(op.tag, ('add', 'replace'))
                self.assertFalse([e.tag for e in op.iter() if e.tag in PLACES], op.get('sel'))
                if op.tag == 'replace':
                    self.assertRegex(op.get('sel'), r'/@(value|min|max)$')

    def test_only_what_the_switch_sets_changes_a_ship(self):
        for patch, word in ((PATCHES['aiscripts/move.idle.xml'], '@$X4LAN_resting'), (PATCHES['aiscripts/trade.find.free.xml'], '@global.$X4LAN_FarTrade == true')):
            for op in ops(patch):
                if op.tag == 'replace':
                    self.assertIn(word, op.text)
        setter = ops(PATCHES['aiscripts/move.idle.xml'])[-1]
        self.assertEqual(setter[0].get('value'), 'global.$X4LAN_FarRest?')   # never named: not one word is written
        exact = setter[0][0].get('exact')
        for word in ('not this.isplayerowned', 'X4LAN_Companies', 'attention lt attention.insector'):
            self.assertIn(word, exact)

    def test_the_switch_is_named_nowhere_else(self):
        self.assertNotIn('native_gate_far_rest', defaults.ON_KEYS)
        self.assertIn('native_gate_far_rest', defaults.EXCLUDED_KEYS)
        self.assertIn('native_gate_far_rest_turns', defaults.EXCLUDED_KEYS)
        root = ET.parse(DEV / 'native_gate_far_rest.xml').getroot()
        event = root.find('.//event_ui_triggered')
        self.assertIn("AddUITriggeredEvent(%s,%s," % (event.get('screen'), event.get('control')), PROBE)


class Probe(unittest.TestCase):
    def raised(self, value, turns=None, last=5000, joins=()):
        import lupa
        lua = lupa.LuaRuntime(unpack_returned_tuples=True)
        lua.execute('cfg={} ticklog={} raised={} joins={}\nfunction ticklog.join_t1(t) return joins[t]==true end\n'
                    'function AddUITriggeredEvent(s,c,p) raised[#raised+1]=s.."/"..c.." "..p.tick.." "..p.idle.." "..p.trade end')
        cfg = lua.globals().cfg
        cfg.native_gate_far_rest, cfg.native_gate_far_rest_turns = value, turns
        for t in joins:
            lua.globals().joins[t] = True
        body = re.search(r'\nfunction ticklog\.far_rest\(tick\)\n.*?\nend\n', PROBE, re.S)[0]
        lua.execute(body + 'if cfg.native_gate_far_rest~=nil then for t=1,%d do ticklog.far_rest(t) end end' % last)
        return [re.sub(r'\.0\b', '', r) for r in lua.globals().raised.values()]

    def test_raised_once_at_the_start_and_after_a_joins_save(self):
        self.assertEqual(self.raised(None), [])
        self.assertEqual(self.raised(1), ['X4LAN_FarRest/Set 1 1 0'])
        self.assertEqual(self.raised(2), ['X4LAN_FarRest/Set 1 0 1'])
        self.assertEqual(self.raised(3, joins=(901,)), ['X4LAN_FarRest/Set 1 1 1', 'X4LAN_FarRest/Set 901 1 1'])
        self.assertEqual(self.raised(0), ['X4LAN_FarRest/Set 1 0 0'])

    def test_turns(self):
        self.assertEqual(self.raised(3, 1800), ['X4LAN_FarRest/Set 1 1 1', 'X4LAN_FarRest/Set 1801 0 0', 'X4LAN_FarRest/Set 3601 1 1'])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class Applied(unittest.TestCase):
    def both(self, stock):
        path = Path(GAMEDATA) / 'base' / stock
        old, new = ET.parse(path).getroot(), ET.parse(path).getroot()
        gamestarts.apply_diff(new, ET.parse(DEV / PATCHES[stock]).getroot(), PATCHES[stock])
        return old, new

    def test_a_saved_scripts_places_are_the_same(self):
        for stock in PATCHES:
            old, new = self.both(stock)
            places = [[(e.tag, e.get('name') or e.get('label') or '') for e in r.iter() if e.tag in PLACES] for r in (old, new)]
            self.assertEqual(*places)

    def test_idle(self):
        old, new = self.both('aiscripts/move.idle.xml')
        loop = new.find('attention/actions/do_while')
        self.assertEqual([c.tag for c in loop if isinstance(c.tag, str)][:3], ['do_if', 'do_if', 'do_else'])
        self.assertEqual(loop[0].get('value'), 'global.$X4LAN_FarRest?')
        stock = old.find('attention/actions/do_while/do_if').get('value')
        self.assertEqual(stock, '$anchorpos_sector and (@$randpos != $anchorpos_sector) and (not $zone_anchor.exists or (this.zone != $zone_anchor))')
        # without a rest: X4's own condition, waits and way back, word for word
        plain = loop.findall('do_if')[1].get('value').replace('@$X4LAN_resting or ', '')
        self.assertEqual(re.sub(r'[()]', '', plain), re.sub(r'[()]', '', stock))
        wait = loop.find('wait')
        self.assertTrue(wait.get('min').startswith('if not @$X4LAN_resting then 100ms else '))
        self.assertTrue(wait.get('max').startswith('if not @$X4LAN_resting then 500ms else '))
        self.assertEqual(len(new.findall('interrupts/handler')), len(old.findall('interrupts/handler')) + 1)
        labels = {e.get('name') for e in new.iter('label')}
        self.assertIn(new.findall('interrupts/handler')[-1].find('actions/abort_called_scripts').get('resume'), labels)

    def test_trader(self):
        _, new = self.both('aiscripts/trade.find.free.xml')
        rows = [(e.get('min'), e.get('max')) for e in new.find('attention/actions').iter('set_value') if e.get('name') == '$idleduration']
        self.assertEqual(len(rows), 2)
        self.assertTrue(rows[0][0].endswith(' then 20s else 10s') and rows[0][1].endswith(' then 240s else 120s'))
        self.assertEqual(rows[1], ('5s', '10s'))


if __name__ == '__main__':
    unittest.main()
