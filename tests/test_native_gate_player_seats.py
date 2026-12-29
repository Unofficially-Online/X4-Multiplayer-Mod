"""A player's place in the scripts' list is that player's number, also behind an empty seat (native_gate_player_groups.xml).

The list of the players in the session closes up when one in the middle has left: players 1 and 3 arrive as two players
with the numbers 1 and 3. Every script of ours asks for player k as the k-th, so the naming puts the empty seat back.
The naming's own lines are run here as they stand in the file."""
import importlib.util
from pathlib import Path
import re
import sys
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
GROUPS = ROOT / 'tools' / 'dev' / 'native_gate_player_groups.xml'
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
spec = importlib.util.spec_from_file_location('native_gate_defaults_seats', ROOT / 'tools' / 'dev' / 'native_gate_defaults.py')
defaults = importlib.util.module_from_spec(spec)
spec.loader.exec_module(defaults)


class X4List(list):
    count = property(len)


def value(text, names, event):
    """One of the naming's expressions, X4's words in Python's."""
    text = re.sub(r"global\.\$(\w+)\?", r"('global.\1' in names)", text)
    text = re.sub(r"global\.\$(\w+)", r"names['global.\1']", text)
    text = re.sub(r"\$(\w+)", r"names['\1']", text)
    text = text.replace('.{', '[-1 + ').replace('}', ']').replace(')i', ')').replace(' lt ', ' < ').replace('null', 'None')
    text = text.replace('event.param3', 'event')
    made = eval(text, {'names': names, 'event': event})
    return X4List(made) if type(made) is list else made


def key(name):
    return name.replace('$', '') if name.startswith('global.') else name[1:]


def run(actions, names, event):
    for one in actions:
        if one.tag == 'set_value':
            names[key(one.get('name'))] = value(one.get('exact'), names, event)
        elif one.tag == 'remove_value':
            del names[key(one.get('name'))]
        elif one.tag == 'append_to_list':
            names[key(one.get('name'))].append(value(one.get('exact'), names, event))
        elif one.tag == 'do_if':
            if value(one.get('value'), names, event):
                run(one, names, event)
        elif one.tag == 'do_while':
            while value(one.get('value'), names, event):
                run(one, names, event)
        elif one.tag == 'do_all':
            for n in range(1, value(one.get('exact'), names, event) + 1):
                names[key(one.get('counter'))] = n
                run(one, names, event)
        else:
            raise AssertionError(one.tag)


def naming():
    root = ET.parse(GROUPS).getroot()
    cues = {e.get('name'): e for e in root.iter('cue')}
    return list(cues['X4LAN_PlayerGroupsSlots'].find('actions')), list(cues['X4LAN_PlayerGroupsPlayers'].find('actions'))


def seats(here, names=None):
    """The list the naming makes of the players here {number: person}, told as the probe tells them (player_groups in
    native_gate_ui_replay_core.lua: the numbers first, only when they are not 1, 2, 3 ...)."""
    names = {} if names is None else names
    numbers = X4List(float(k) for k in sorted(here))
    told, players = naming()
    if numbers[-1] != len(numbers):
        event = X4List(numbers)
        plain = [ET.fromstring(ET.tostring(e).replace(b'.clone', b'')) for e in told]
        run(plain, names, event)
    upto = next(i for i, e in enumerate(players) if e.tag == 'do_if' and e.get('value') == '$New.count gt 1')
    run(players[:upto], names, X4List(here[k] for k in sorted(here)))
    return list(names['New']), names


class SeatTests(unittest.TestCase):
    def test_a_players_place_is_that_players_number(self):
        for here in ({1: 'a'}, {1: 'a', 2: 'b'}, {1: 'a', 3: 'c'}, {2: 'b'}, {1: 'a', 4: 'd', 8: 'h'}, {k: str(k) for k in range(1, 9)}):
            made, names = seats(here)
            self.assertEqual(made, [here.get(k) for k in range(1, max(here) + 1)], here)
            self.assertEqual([n for n in names if n.startswith('global.')], [])

    def test_a_save_with_a_closed_list_is_set_right_and_an_empty_seat_is_filled_again(self):
        made, names = seats({1: 'a', 3: 'c'}, {'global.X4LAN_PlayerSlots': X4List([1.0, 3.0])})
        self.assertEqual(made, ['a', None, 'c'])
        self.assertNotIn('global.X4LAN_PlayerSlots', names)
        self.assertEqual(seats({1: 'a', 2: 'b', 3: 'c'}, names)[0], ['a', 'b', 'c'])

    def test_each_players_own_script_takes_what_is_theirs_and_nobody_elses(self):
        here = {1: 'a', 3: 'c'}
        made, _ = seats(here)
        for text in (defaults.slot_relay_md, defaults.approach_slot_md):
            for k in range(1, 9):
                guard = next(e.get('value') for e in ET.fromstring(text(k).split('?>', 1)[1]).iter('do_if') if 'X4LAN_Players' in e.get('value'))
                asked = int(re.search(r'@global\.\$X4LAN_Players\.\{(\d)\} == player\.entity', guard).group(1))
                self.assertEqual(asked, k)
                self.assertEqual(asked <= len(made) and made[asked - 1] is not None, k in here)

    def test_every_reader_of_a_place_bears_an_empty_seat(self):
        """'.exists' of a seat nobody sits in is asked with X4's '@' in the scripts that walk the list."""
        for path in sorted((ROOT / 'tools' / 'dev').glob('native_gate_*.xml')):
            text = path.read_text(encoding='utf-8')
            for name in re.findall(r'<set_value name="(\$\w+)" exact="global\.\$X4LAN_Players\.\{\$\w+\}"/>', text):
                for found in re.finditer(r'(?<![\w@.])' + re.escape(name) + r'\.exists', text):
                    self.fail(f'{path.name}: {name}.exists without @ at {text.count(chr(10), 0, found.start()) + 1}')


if __name__ == '__main__':
    unittest.main()
