"""tools/dev/native_gate_save_look.py (components of a save by their IDs) against the passes it replaces in a continue, on
synthetic saves at block sizes that put every line end on a block's edge somewhere. No X4, no real save."""
import gzip
import random
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
import native_gate_save_lines as save_lines  # noqa: E402
import native_gate_save_look as save_look  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402


def world(seed, newline='\n'):
    """(text, IDs inside sectors, IDs outside them): a galaxy of clusters, their sectors, zones and what stands in them."""
    rng = random.Random(seed)
    lines = ['<?xml version="1.0" encoding="utf-8"?>', '<savegame>', '<info>', '<game start="x" seed="1" build="2"/>', '</info>',
             '<universe>']
    number, inner, outer = [0x100], [], []

    def add(cls, into, empty=False):
        number[0] += rng.randint(1, 40)
        into.append(number[0])
        macro = f' macro="{cls}_{number[0]:x}&amp;m"' if rng.random() > 0.1 else ''
        owner = ' owner="player"' if rng.random() < 0.3 else ''
        lines.append(f'<component class="{cls}"{macro} connection="space"{owner} id="[0x{number[0]:x}]"' + ('/>' if empty else '>'))

    def inside(budget):
        for _ in range(rng.randint(0, 3)):
            if budget > 0:
                empty = rng.random() < 0.3
                add(rng.choice(['zone', 'ship_m', 'room', 'station', 'npc']), inner, empty)
                if not empty:
                    lines.append(f'<listeners listener="[0x{rng.choice(inner):x}]"/>')   # an ID named by another line
                    inside(budget - 1)
                    lines.append('</component>')
    add('galaxy', outer)
    for _ in range(rng.randint(1, 3)):
        add('cluster', outer)
        for _ in range(rng.randint(1, 3)):
            add('sector', inner)
            lines.append('<filter class="sector" id="[0x5]"/>')   # no component's line
            inside(5)
            lines.append('</component>')
        add('highway', outer, empty=True)
        lines.append('</component>')
    lines += ['</component>', '</universe>', '<md>', '<script id="7" name="Other">', '<cue id="1"/>', '</script>',
              '<script id="8" name="Wanted">', '<cue id="2" time="4">', '<vars>', '</vars>', '</cue>', '</script>', '</md>', '</savegame>']
    return newline.join(lines) + newline, inner, outer


class SaveLook(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def write(self, text):
        path = Path(self.tmp.name) / 'save.xml.gz'
        with gzip.open(path, 'wb') as out:
            out.write(text.encode('utf-8'))
        return path

    def sized(self, size):
        real = save_lines.blocks
        return mock.patch.object(save_lines, 'blocks', lambda p, n=size: real(p, n))

    def test_the_records_equal_the_whole_walks(self):
        for seed in range(25):
            text, inner, _ = world(seed, '\r\n' if seed % 2 else '\n')
            path, rng = self.write(text), random.Random(seed)
            asked = rng.sample(inner, max(1, len(inner) // 2)) + [0xdeadbeef]   # the last: not in the save
            want = session_start.components(path, [f'{n:016x}' for n in asked])
            for size in (9, 301, 1 << 20):
                with self.sized(size):
                    _, found, _ = save_look.look(path, asked)
                self.assertEqual({f'{n:016x}': save_look.record(c) for n, c in found.items()}, want, (seed, size))

    def test_what_stands_in_no_sector_is_refused_not_guessed(self):
        for seed in range(8):
            text, _, outer = world(seed)
            path = self.write(text)
            for n in outer:
                for size in (9, 1 << 20):
                    with self.sized(size), self.assertRaises(save_look.NotFoundHere):
                        save_look.look(path, [n])

    def test_an_id_twice_and_a_save_on_one_line_are_refused(self):
        text, inner, _ = world(3)
        line = next(x for x in text.split('\n') if f' id="[0x{inner[-1]:x}]"' in x and '<component' in x)
        twice = text.replace(line + '\n', line + '\n' + line + '\n' + ('' if line.endswith('/>') else '</component>\n'), 1)
        with self.assertRaises(save_look.NotFoundHere):
            save_look.look(self.write(twice), [inner[-1]])
        with self.assertRaises(save_look.NotFoundHere):
            save_look.look(self.write(text.replace('\n', '')), [inner[0]])

    def test_the_script_s_lines_and_the_first_block(self):
        text, _, _ = world(4)
        for size in (9, 64, 1 << 20):
            with self.sized(size):
                first, found, lines = save_look.look(self.write(text), [], 'Wanted')
            self.assertEqual(found, {})
            self.assertEqual([x.strip() for x in lines], [b'<script id="8" name="Wanted">', b'<cue id="2" time="4">', b'<vars>',
                                                          b'</vars>', b'</cue>', b'</script>'])
            self.assertTrue(first.startswith(b'\n<?xml'))


if __name__ == '__main__':
    unittest.main()
