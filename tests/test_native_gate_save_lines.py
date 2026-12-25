"""tools/dev/native_gate_save_lines.py (a save's component lines at C speed) and the passes on it, each against the
ElementTree reading of before on synthetic saves (one element per line, as X4 writes them; blocks cut small so that
every line end falls on a block's edge somewhere)."""
import gzip
import random
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
import native_gate_save_lines as save_lines  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402


def et_components(path, ids):
    """session_start.components as it was until 11 Dec (ElementTree), the reference."""
    wanted, out, stack = set(ids), {}, []
    with gzip.open(path, 'rb') as source:
        for event, e in ET.iterparse(source, events=('start', 'end')):
            if event == 'end':
                stack.pop()
                continue
            stack.append(e)
            if e.tag != 'component' or not session_start.SAVED_ID.fullmatch(e.get('id', '')):
                continue
            saved = f"{int(e.get('id')[3:-1], 16):016x}"
            if saved not in wanted:
                continue
            above = [n for n in stack[:-1] if n.tag == 'component']
            out[saved] = {'class': e.get('class'), 'macro': e.get('macro'), 'owner': e.get('owner'),
                          'zone': next((n.get('macro') for n in reversed(above) if n.get('class') == 'zone'), None),
                          'sector': next((n.get('macro') for n in reversed(above) if n.get('class') == 'sector'), None)}
            holder = next((n for n in reversed(above) if n.get('class') == 'station' or n.get('class', '').startswith('ship_')), None)
            if holder is not None:
                out[saved]['in'] = {key: holder.get(key) for key in ('id', 'class', 'macro', 'owner')}
    return out


def synthetic_save(seed, newline='\n'):
    """A save of nested components (sectors, zones, ships, rooms, empty ones), other elements between them, an entity
    in a macro, a zone without a macro, a component line with more after its tag."""
    rng = random.Random(seed)
    lines, ids = ['<?xml version="1.0" encoding="utf-8"?>', '<savegame>', '<info>', '<game start="x" seed="1"/>', '</info>',
                  '<universe>'], []
    number = [0x100]

    def component(depth, cls, macro=True):
        number[0] += rng.randint(1, 40)
        ids.append(f'{number[0]:016x}')
        indent = ' ' * depth
        attrs = f'class="{cls}"' + (f' macro="{cls}_m{number[0]:x}&amp;x"' if macro else '') + f' id="[0x{number[0]:x}]"'
        attrs += ' owner="player"' if rng.random() < 0.3 else ''
        return indent, attrs

    def tree(depth, budget):
        for _ in range(rng.randint(1, 4)):
            if budget <= 0:
                return
            cls = rng.choice(['sector', 'zone', 'zone', 'ship_m', 'room', 'cockpit', 'npc'])
            indent, attrs = component(depth, cls, macro=rng.random() > 0.1)
            if rng.random() < 0.3:
                lines.append(f'{indent}<component {attrs}/>')
                continue
            lines.append(f'{indent}<component {attrs}>')
            lines.append(f'{indent} <offset><position x="1" y="2" z="3"/></offset>')
            lines.append(f'{indent} <connections>')
            lines.append(f'{indent}  <connection connection="c{budget}">')
            tree(depth + 3, budget - rng.randint(1, 3))
            lines.append(f'{indent}  </connection>')
            lines.append(f'{indent} </connections>')
            lines.append(f'{indent}</component>')
    tree(1, 9)
    lines += ['</universe>', '</savegame>']
    return newline.join(lines) + newline, ids


class SaveLines(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, text, name='save.xml.gz'):
        path = Path(self.tmp.name) / name
        with gzip.open(path, 'wb') as out:
            out.write(text.encode('utf-8'))
        return path

    def test_blocks_are_whole_lines_led_by_a_line_end(self):
        text, _ = synthetic_save(1)
        path = self.write(text)
        for size in (1, 7, 64, 1 << 20):
            got = list(save_lines.blocks(path, size))
            self.assertTrue(all(b.startswith(b'\n') for b in got))
            self.assertEqual(b''.join(got), b'\n' + text.encode()[:-1])   # the save, the last line end left out

    def test_component_lines_at_every_block_size(self):
        text, _ = synthetic_save(2, newline='\r\n')
        path = self.write(text)
        want = []
        for line in text.encode().split(b'\r\n'):
            s = line.strip()
            if s.startswith(b'<component'):
                want.append((False, s[len(b'<component'):s.index(b'>')].rstrip(b'/'), s.endswith(b'/>')))
            elif s.startswith(b'</component>'):
                want.append((True, b'', False))
        for size in (5, 333, 1 << 20):
            real = save_lines.blocks
            with mock.patch.object(save_lines, 'blocks', lambda p, n=size: real(p, n)):
                got = [(c, a.rstrip(b'/'), e) for c, a, e in save_lines.component_lines(path)]
            self.assertEqual([(c, a.strip(), e) for c, a, e in got], [(c, a.strip(), e) for c, a, e in want])

    def test_attributes_as_elementtree_reads_them(self):
        raw = b' class="zone" macro="a&amp;b&lt;c" id="[0x1f]" x:y="1" data-id="9"'
        self.assertEqual(save_lines.attributes(raw),
                         {'class': 'zone', 'macro': 'a&b<c', 'id': '[0x1f]', 'x:y': '1', 'data-id': '9'})
        self.assertEqual(save_lines.attributes(raw.replace(b' x:y="1"', b'')), ET.fromstring(b'<c' + raw.replace(b' x:y="1"', b'') + b'/>').attrib)
        self.assertIsNone(save_lines.value(None))

    def test_components_equal_elementtree(self):
        for seed in range(12):
            text, ids = synthetic_save(seed, newline='\r\n' if seed % 2 else '\n')
            path = self.write(text, f'save{seed}.xml.gz')
            rng = random.Random(seed)
            asked = rng.sample(ids, max(1, len(ids) // 2)) + ['00000000deadbeef']
            for size in (9, 1 << 20):
                real = save_lines.blocks
                with mock.patch.object(save_lines, 'blocks', lambda p, n=size: real(p, n)):
                    self.assertEqual(session_start.components(path, asked), et_components(path, asked), (seed, size))

    def header_save(self, player, ships='', name='h.xml.gz', start='x4ep1_gamestart_terran1'):
        """An X4-shaped save: the info block, a sector and zone, the given lines in the zone, then more components."""
        return self.write('\n'.join([
            '<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<info>', '<save name="s" date="1"/>',
            f'<game id="X4" version="900" build="634655" time="7.5" start="{start}" seed="42"/>', '<patches>',
            '<patch extension="a" version="900"/>', '</patches>', '</info>', '<universe>',
            '<component class="galaxy" macro="xu_ep2_universe_macro" id="[0x1]">',
            ' <component class="sector" macro="cluster_1_sector001_macro" id="[0x2]">',
            '  <component class="zone" macro="zone001_macro" id="[0x3]">', *player, *ships.split('\n'),
            '  </component>', ' </component>',
            ' <component class="sector" macro="cluster_9_sector001_macro" id="[0x90]">',
            '  <component class="ship_l" macro="ship_far_macro" id="[0x91]" owner="player"/>', ' </component>',
            '</component>', '</universe>', '<signature>abc</signature>', '</savegame>', '']), name)

    def same_header(self, path, ship=None):
        import native_gate_scenarios as scenarios
        try:
            want = scenarios._header_tree(path, ship)
        except ValueError as error:
            with self.assertRaises(ValueError) as got:
                scenarios.snapshot_header(path, ship)
            self.assertEqual(str(got.exception), str(error))
            return None
        self.assertEqual(scenarios.snapshot_header(path, ship), want)
        return want

    def test_header_aboard_a_ship(self):
        got = self.same_header(self.header_save([
            '   <component class="ship_m" macro="ship_a_macro" id="[0xa0]" owner="player">',
            '    <component class="cockpit" macro="c" id="[0xa1]">', '     <component class="player" id="[0xa2]" name="P"/>',
            '    </component>', '   </component>',
            '   <component class="player" id="[0xb2]"/>']))
        self.assertEqual(got['player'], {'ship': '00000000000000a0', 'macro': 'ship_a_macro', 'sector': 'cluster_1_sector001_macro'})
        self.assertEqual(got['seed'], '42')

    def test_header_on_foot(self):
        walking = ['   <component class="station" macro="st" id="[0xc0]">', '    <component class="room" macro="r" id="[0xc1]">',
                   '     <component class="player" id="[0xc2]" lastcontrolled="[0x91]"/>', '    </component>', '   </component>']
        got = self.same_header(self.header_save(walking))
        self.assertEqual(got['player']['ship'], '0000000000000091')
        self.assertIs(got['player']['aboard'], False)
        self.assertEqual(got['player']['sector'], 'cluster_9_sector001_macro')
        no_last = [line.replace(' lastcontrolled="[0x91]"', '') for line in walking]
        self.same_header(self.header_save(no_last, name='h2.xml.gz'))                  # refused, the same words
        self.same_header(self.header_save(no_last, name='h3.xml.gz'), ship='91')      # the sidecar's ship
        self.same_header(self.header_save(no_last, name='h4.xml.gz'), ship='77')      # not in the save: refused
        self.same_header(self.header_save([line.replace('[0x91]', '[0x3]') for line in walking], name='h5.xml.gz'))   # no ship
        self.same_header(self.header_save(['   <component class="npc" id="[0xd0]"/>'], name='h6.xml.gz'))   # no player

    def test_header_of_a_shipless_start(self):
        """15 Dec (starts-3): a shipless start (Queen's Herald: on foot in a briefing room aboard an NPC ship) names no
        ship of the player's, even the one it stands in; its sector and room are read; outside a room the room is None."""
        import native_gate_scenarios as scenarios
        aboard_npc = ['   <component class="ship_l" macro="ship_npc_macro" id="[0xe0]" owner="boron">',
                      '    <component class="room" macro="r" id="[0xe1]">', '     <component class="player" id="[0xe2]"/>',
                      '    </component>', '   </component>']
        got = scenarios.snapshot_header(self.header_save(aboard_npc, name='s1.xml.gz'), shipless=True)
        self.assertEqual(got['player'], {'ship': None, 'macro': None, 'sector': 'cluster_1_sector001_macro', 'aboard': False,
                                         'room': '00000000000000e1', 'place': 'room', 'shipless': True})
        self.assertEqual(scenarios.snapshot_header(self.header_save(aboard_npc, name='s2.xml.gz'))['player']['ship'],
                         '00000000000000e0')   # without the flag: the NPC ship, as before
        # ...and whose it is, with what a continue needs to give slot 1 its own ship (GitHub issue 47); both readers alike
        got = self.same_header(self.header_save([line.replace('id="[0xe2]"', 'id="[0xe2]" lastcontrolled="[0x91]"') for line in aboard_npc],
                                                name='s4.xml.gz'))
        self.assertEqual(got['player'], {'ship': '00000000000000e0', 'macro': 'ship_npc_macro', 'sector': 'cluster_1_sector001_macro',
                                         'owner': 'boron', 'last': '0000000000000091', 'room': '00000000000000e1', 'place': 'room',
                                         'place_macro': 'r'})
        own = self.same_header(self.header_save([line.replace('owner="boron"', 'owner="player"') for line in aboard_npc], name='s5.xml.gz'))
        self.assertNotIn('owner', own['player'])
        loose = ['   <component class="player" id="[0xe3]"/>']
        got = scenarios.snapshot_header(self.header_save(loose, name='s3.xml.gz'), shipless=True)
        self.assertEqual((got['player']['room'], got['player']['place'], got['player']['sector']),
                         (None, None, 'cluster_1_sector001_macro'))

    def test_header_of_a_save_in_another_shape_is_read_by_elementtree(self):
        path = self.write('<savegame><info><game start="s" seed="1"/></info><component class="ship_s" macro="m" id="[0x5]">'
                          '<component class="player" id="[0x6]"/></component></savegame>', 'one-line.xml.gz')
        self.assertEqual(self.same_header(path)['player']['ship'], '0000000000000005')

    def test_scan_lines_number_as_enumerate(self):   # native_gate_player_refs.numbered_lines (the scan's skip)
        import native_gate_player_refs as refs
        for n, text in enumerate(['a\n\n<component x="1">\n  <md>\nb\n<value v="[0x1]"/>\nlast', 'one\r\n\r\n<script id="1">\r\n',
                                  synthetic_save(3)[0], '']):
            path = self.write(text, f'n{n}.xml.gz')
            want = list(enumerate(text.encode().splitlines(keepends=True), 1))
            for size in (1, 3, 50, 1 << 20):
                with mock.patch.object(refs, 'BLOCK', size):
                    self.assertEqual(list(refs.numbered_lines(path, lambda: None)), want, (n, size))
                    got = list(refs.numbered_lines(path, lambda: refs.IDLE_STARTS))
                    self.assertEqual(got, [(k, line) for k, line in want if refs.IDLE_STARTS.match(b'\n' + line)], (n, size))

    def test_components_refuses_a_twice_saved_component(self):
        path = self.write('<savegame>\n<component class="ship_s" id="[0x5]"/>\n<component class="ship_s" id="[0x5]"/>\n</savegame>\n')
        with self.assertRaises(session_start.SessionError):
            session_start.components(path, ['0000000000000005'])


if __name__ == '__main__':
    unittest.main()
