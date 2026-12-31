"""The continue's copy in its fast form (launcher/onecopy.py, X4MP_COPY_NATIVE): the text it writes, the players it keeps and
takes out, its flight counts and its refusals are those of the line by line copy (X4MP_COPY_RUNS=0), for the saves of
test_launcher_milestone and lines placed where a place begins or ends, at any block size, with and without edits.
Synthetic saves only."""
import gzip
import os
import random
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from test_launcher_copy_runs import FOOT, REST, odd_lines
from test_launcher_milestone import save_text
from lockstep.launcher import milestone, onecopy  # noqa: E402 (tests.test_launcher_milestone puts src on the path)

# The movement of player 2's ship on a highway, in X4's own form (a save of 25 Dec, IDs changed): its place is the way done,
# 0 to 1, and only the movement has it; the ship's <offset> behind it says no z at all. Its halves count from the highway (0x29).
RIDES = ('<movement throttle="0.5" player="1" class="player">\n<offset>\n<position x="-0.06267" y="8.62" z="0.7466"/>\n</offset>\n'
         '<velocity>\n<linear z="0.0511928"/>\n</velocity>\n<acceleration/>\n<position>\n'
         '<read space="[0x29]" avoidbigobjects="1" avoidsmallobjects="1">\n<offset>\n<position x="-0.06267" y="8.62" z="0.7441"/>\n'
         '</offset>\n<velocity>\n<linear z="0.0511928"/>\n</velocity>\n<acceleration/>\n</read>\n'
         '<write space="[0x29]" avoidbigobjects="1" avoidsmallobjects="1">\n<offset>\n<position x="-0.06267" y="8.62" z="0.7466"/>\n'
         '</offset>\n<velocity>\n<linear z="0.0511928"/>\n</velocity>\n<acceleration/>\n</write>\n</position>\n'
         '<targetpoints>\n<targetpoint refobject="[0x5]" behavior="playerautopilot2">\n<offset>\n</offset>\n</targetpoint>\n'
         '</targetpoints>\n<flightcontrolmodel type="spline"/>\n<transition/>\n</movement>\n')


def flown(own, read, write, space='[0x4]', refs=('', '', '')):
    """The movement of a ship in free flight, steered by its player, in X4's own form: its place three times over."""
    def place(z):
        return f'<offset>\n<position x="21463.533" y="-1500" z="{z}"/>\n<rotation yaw="15.7019"/>\n</offset>\n'
    speed = '<velocity>\n<linear x="58.8429" z="209.314"/>\n</velocity>\n<acceleration/>\n'
    refs = [f' refobject="{ref}"' if ref else '' for ref in refs]
    return (f'<movement throttle="1"{refs[0]} player="1" class="player">\n' + place(own) + speed + '<position>\n'
            f'<read space="[0x4]"{refs[1]} avoidbigobjects="1">\n' + place(read) + speed + '</read>\n'
            f'<write space="{space}"{refs[2]} avoidbigobjects="1">\n' + place(write) + speed + '</write>\n</position>\n'
            '<targetpoints/>\n<transition/>\n</movement>\n')


def on_autopilot(movement, ship='[0x69534]'):
    """The same movement with X4's autopilot flying the ship, in X4's own form."""
    return movement.replace('<position>\n<read', f'<autopilot id="{ship}"/>\n<position>\n<read', 1).replace(
        '<targetpoints/>\n', '<targetpoints>\n<targetpoint refobject="[0x5]" behavior="playerautopilot2" travel="1">\n<offset>\n'
        '</offset>\n</targetpoint>\n</targetpoints>\n<flightcontrolmodel type="spline"/>\n', 1)


OLD, NEW = '16292.891', '16303.356'
IDENTITY = ('<script id="12" name="X4LAN_PlayerIdentity">\n<cue id="1" name="A" state="waiting">\n<vars>\n'
            '<value name="$x" type="integer" value="1"/>\n</vars>\n</cue>\n</script>\n')
SHAPES = [dict(players=2), dict(players=2, flying=True), dict(players=2, slot2_suit=True), dict(players=2, slot2_suit=True, left=None),
          dict(players=2, p1_in_ship=False, p1_last='[0x69534]'), dict(players=1), dict(players=1, flying=True)]
BLOCKS = (None, 40, 64, 300, 4096)


class CopyFastTests(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = Path(held.name)

    def copy(self, data, fast, block=None, keep=None, rest=REST, edits=None):
        save, out = self.root / 'save.xml.gz', self.root / 'out.xml.gz'
        save.write_bytes(data)
        report, tally = {}, {}
        with mock.patch.dict(os.environ, {milestone.RUNS_SWITCH: '1' if fast else '0', milestone.FAST_SWITCH: ''}), \
                mock.patch.object(onecopy, 'BLOCK', block or onecopy.BLOCK), \
                mock.patch.object(onecopy, 'READ', 7 if block else onecopy.READ):
            kept, removed = milestone.one_player(save, out, keep, rest, report, edits, tally)
        return (gzip.decompress(out.read_bytes()), kept, removed, report, tally['lines']), tally, out.read_bytes()[10:]

    def same(self, text, blocks=BLOCKS, took='on', **kwargs):
        data = gzip.compress(text.encode('utf-8'))
        want, _, stream = self.copy(data, False, **kwargs)
        for block in blocks:
            with self.subTest(block=block):
                got, tally, again = self.copy(data, True, block, **kwargs)
                self.assertEqual(got, want)
                self.assertTrue(tally['fast'].startswith(took), tally['fast'])
                self.assertEqual(again, stream)   # the deflate stream too: savepack makes it again
        return want

    def texts(self):
        for shape in SHAPES:
            text = save_text(**shape)
            yield shape, text
            yield shape, odd_lines(text).replace('</md>\n', IDENTITY + '</md>\n', 1)

    def test_the_continue_tests_saves_copy_alike(self):
        for shape, text in self.texts():
            for rest in (REST, [], None):
                with self.subTest(shape=shape, rest=rest):
                    self.same(text, rest=rest)

    def riding(self):
        text = save_text(2)
        ship = text.index('id="[0x3ce11]"')
        begin = text.index('<movement', ship)
        return text[:begin] + RIDES + text[text.index('</movement>\n', begin) + len('</movement>\n'):]

    def test_a_ship_of_another_player_keeps_place_and_speed(self):
        agent = RIDES[RIDES.index('<position>\n'):RIDES.index('</position>\n') + len('</position>\n')]
        moves = '<movement class="navigation">\n' + agent + '<flightcontrolmodel type="linear"/>\n<transition/>\n</movement>\n<offset>'
        copied = self.same(self.riding(), rest=None)[0].decode()
        self.assertIn(moves, copied)
        self.assertEqual(copied.count('class="player">'), 1)   # X4's own player's ship alone has a player's movement
        self.assertNotIn('playerautopilot2', copied)

    def test_a_ship_at_rest_keeps_its_place_alone(self):
        copied = self.same(self.riding())[0].decode()
        ship = copied[copied.index('id="[0x3ce11]"'):]
        ship = ship[:ship.index('</movement>')]
        self.assertEqual((ship.count('z="0.7466"'), ship.count('z="0.7441"'), ship.count('<velocity/>'), ship.count('0.0511928')), (1, 1, 2, 0))

    def test_the_switch_leaves_the_movement_out_as_before(self):
        with mock.patch.dict(os.environ, {milestone.FLIES_SWITCH: '0'}):
            copied = self.same(self.riding(), rest=None)[0].decode()
        self.assertNotIn('0.7466', copied)

    def flying(self, first, second):
        text = save_text(2)
        for ship, movement in (('[0x69534]', first), ('[0x3ce11]', second)):
            begin = text.index('<movement', text.index(f'id="{ship}"'))
            text = text[:begin] + movement + text[text.index('</movement>\n', begin) + len('</movement>\n'):]
        return text

    def places(self, copied, ship):
        part = copied[copied.index(f'id="{ship}"'):]
        part = part[:part.index('</movement>')]
        return re.findall(r'<position x="21463.533" y="-1500" z="([^"]*)"/>', part), part

    def test_every_players_ship_at_rest_starts_at_its_newest_place(self):
        # X4's own player's ship starts from <read>, every other one from <write>: whichever half the save has as the newer
        for own_first, own_second in (((OLD, NEW), (NEW, OLD)), ((NEW, OLD), (OLD, NEW)), ((OLD, NEW), (OLD, NEW))):
            with self.subTest(first=own_first, second=own_second):
                copied, _, _, report, _ = self.same(self.flying(flown(NEW, *own_first), flown(NEW, *own_second)))
                copied = copied.decode()
                first, part = self.places(copied, '[0x69534]')
                self.assertEqual((first, 'class="player"' in part), ([NEW, NEW, NEW], True))
                second, part = self.places(copied, '[0x3ce11]')
                self.assertEqual((second, 'class="navigation"' in part), ([NEW, NEW], True))
                self.assertEqual((report['places'], copied.count('209.314'), copied.count('<rotation yaw="15.7019"/>')), (2, 0, 5))

    def test_a_flight_kept_or_the_switch_leaves_both_places_as_saved(self):
        text = self.flying(flown(NEW, OLD, NEW), flown(NEW, NEW, OLD))
        kept = self.same(text, rest=None)[0].decode()
        self.assertEqual((self.places(kept, '[0x69534]')[0], self.places(kept, '[0x3ce11]')[0]), ([NEW, OLD, NEW], [NEW, OLD]))
        with mock.patch.dict(os.environ, {milestone.PLACE_SWITCH: '0'}):
            copied, _, _, report, _ = self.same(text)
        copied = copied.decode()
        self.assertEqual((self.places(copied, '[0x69534]')[0], self.places(copied, '[0x3ce11]')[0]), ([NEW, OLD, NEW], [NEW, OLD]))
        self.assertEqual((report['places'], report['still']), (0, 3))

    def test_a_ship_on_x4s_autopilot_starts_with_it_off(self):
        # X4's own player's ship: written as one flown by hand, whichever half has the newer place
        by_hand = flown(NEW, OLD, NEW)
        copied, _, _, report, _ = self.same(self.flying(on_autopilot(by_hand), flown(NEW, NEW, OLD)))
        plain, _, _, other, _ = self.same(self.flying(by_hand, flown(NEW, NEW, OLD)))
        self.assertEqual(copied, plain)
        self.assertEqual((report['helms'], other['helms'], report['places']), (1, 0, 2))
        self.assertIn('throttle="1"', self.places(copied.decode(), '[0x69534]')[1])

    def test_the_autopilot_stays_as_saved_with_a_flight_kept_or_the_switch(self):
        text = self.flying(on_autopilot(flown(NEW, OLD, NEW)), flown(NEW, NEW, OLD))
        kept = self.places(self.same(text, rest=None)[0].decode(), '[0x69534]')[1]
        with mock.patch.dict(os.environ, {milestone.AUTOPILOT_SWITCH: '0'}):
            copied, _, _, report, _ = self.same(text)
        left = self.places(copied.decode(), '[0x69534]')[1]
        for part in (kept, left):
            self.assertEqual((part.count('<autopilot id="[0x69534]"/>'), part.count('type="spline"')), (1, 1))
        self.assertEqual((report['helms'], 'playerautopilot2' in kept, 'playerautopilot2' in left), (0, True, False))

    def test_a_flight_model_without_the_autopilot_stays(self):
        movement = flown(NEW, OLD, NEW).replace('<transition/>', '<flightcontrolmodel type="spline"/>\n<transition/>')
        copied, _, _, report, _ = self.same(self.flying(movement, flown(NEW, NEW, OLD)))
        self.assertEqual((report['helms'], self.places(copied.decode(), '[0x69534]')[1].count('type="spline"')), (0, 1))

    def test_edits_behind_the_changed_place_meet_their_lines(self):
        text = self.flying(on_autopilot(flown(NEW, OLD, NEW)), flown(NEW, NEW, OLD))
        want = [line for line in text.splitlines(True) if 'class="cockpit"' in line][0]
        number = text.splitlines(True).index(want) + 1
        copied = self.same(text, edits={number: ('after', b'<new/>\n')})[0].decode()
        self.assertIn(want + '<new/>\n', copied)

    def test_only_a_free_flight_with_one_newer_place_is_changed(self):
        zone = f'{4:016x}'

        def one(text, zone=zone):
            lines = [line.encode() + b'\r\n' for line in text.splitlines()]
            got = milestone.one_place(lines, zone)
            if got is not None:
                self.assertEqual((len(got), {line[-2:] for line in got}), (len(lines), {b'\r\n'}))
                self.assertEqual(sum(a != b for a, b in zip(got, lines)), 1)   # one line of the save
            return got is not None
        same = '[0xd9f9d]'
        self.assertTrue(one(flown(NEW, OLD, NEW)))
        self.assertTrue(one(flown(NEW, NEW, OLD)))
        self.assertTrue(one(flown(NEW, NEW, OLD, refs=(same,) * 3)))        # flown relative to one thing: all three the same way
        self.assertFalse(one(flown(NEW, NEW, NEW)))                         # it stands
        self.assertFalse(one(flown('1', OLD, NEW)))                         # no half has the movement's own place
        self.assertFalse(one(flown(NEW, OLD, NEW), None))                   # not in a zone
        self.assertFalse(one(flown(NEW, OLD, NEW), f'{5:016x}'))            # its place counts from something else
        self.assertFalse(one(flown(NEW, OLD, NEW, space='[0x5]')))          # it went from one zone to another in this step
        for refs in ((same, '', ''), ('', same, same), (same, same, '')):
            self.assertFalse(one(flown(NEW, OLD, NEW, refs=refs)))          # not all relative to the same thing
        self.assertFalse(one(RIDES))                                        # a highway: the place is the way done
        turned = flown(NEW, OLD, NEW).replace('<rotation yaw="15.7019"/>\n', '', 1)
        self.assertFalse(one(turned))                                       # the movement's own place is neither half's
        self.assertFalse(one(flown(NEW, OLD, NEW).replace('</read>\n', '')))   # not X4's form

    def test_a_movement_of_another_form_is_left_out(self):
        lines = [line.encode() + b'\r\n' for line in RIDES.splitlines()]
        self.assertEqual({line[-2:] for line in milestone.flies_on(lines)}, {b'\r\n'})
        self.assertEqual(milestone.flies_on(lines[:8] + lines[-1:]), ())            # no <position> of the agent
        self.assertEqual(milestone.flies_on(lines[:8] + lines[9:]), ())             # an end without its beginning
        self.assertEqual(milestone.flies_on(lines[:1] + lines[-1:]), ())

    def test_every_line_can_be_edited_alike(self):
        refs = milestone.tools_refs()
        for shape in (dict(players=2, flying=True), dict(players=2, slot2_suit=True)):
            text = odd_lines(save_text(**shape))
            data = gzip.compress(text.encode('utf-8'))
            for number in range(1, text.count('\n') + 1):
                edits = {number: ('before', b'<new/>\n')}
                with self.subTest(shape=shape, number=number):
                    results = []
                    for fast in (False, True):
                        try:
                            results.append(self.copy(data, fast, 300 if fast else None, edits=edits)[0])
                        except milestone.ContinueError as error:   # a line the copy leaves out
                            results.append(str(error))
                    self.assertEqual(results[1], results[0])
        self.assertEqual(refs.rewrite(b'a\n', ('before', b'b\n')), b'b\na\n')

    def test_many_edits_and_doubled_worlds_copy_alike(self):
        lines = save_text(2, flying=True).splitlines(True)
        galaxy = next(i for i, line in enumerate(lines) if 'class="ship_s"' in line)
        rng = random.Random(4)
        filler = []
        for n in range(400):   # ships of nobody, with parts and empty connections, between the players'
            filler += [f'<component class="ship_m" macro="m" owner="argon" id="[0x{0x900000 + 4 * n:x}]">\n',
                       '<movement class="navigation">\n', '<velocity>\n', '<linear z="5"/>\n', '</velocity>\n', '</movement>\n',
                       '<boost start="1"/>\n', '<sound travel="1"/>\n', '<connections>\n'] + (
                      ['</connections>\n'] if rng.random() < .3 else
                      ['<connection connection="con_engine_01">\n', f'<component class="engine" macro="e" id="[0x{0x900001 + 4 * n:x}]">\n',
                       '<travel active="1"/>\n', '</component>\n', '</connection>\n', '</connections>\n']) + ['</component>\n']
        text = ''.join(lines[:galaxy] + filler + lines[galaxy:])
        edits = {n: ('after', b'<new/>\n') for n in range(galaxy + 3, galaxy + 900, 97)}
        want = self.same(text, (None, 512, 4096), edits=edits)
        self.assertEqual(want[0].count(b'<new/>'), len(edits))

    def test_a_walking_figure_and_the_identity_script_end_alike(self):
        copied = self.same(save_text(2).replace('</md>\n', IDENTITY + FOOT + IDENTITY + '</md>\n', 1))[0]
        self.assertNotIn(b'X4LAN_PlayerIdentity', copied)
        self.assertIn(b'<value name="$slot" type="integer"/>', copied)

    def test_a_save_of_another_shape_is_copied_as_before(self):
        self.same(save_text(2).replace('\n', '\r\n'), took='not taken (CRLF')
        self.same(save_text(2).replace('<component class="zone" macro="', '<component macro="x" class="zone" name="', 1), took='not taken (a component')
        self.same(save_text(2).rstrip('\n'))

    def test_the_refusals_are_the_same(self):
        for text, keep in ((save_text(2).replace('class="player"', 'class="other"'), None), (save_text(2), '123'),
                           (save_text(2).split('<ware ware="weapon_x"')[0], None)):
            said = []
            for fast in (False, True):
                with self.assertRaises(milestone.ContinueError) as caught:
                    self.copy(gzip.compress(text.encode('utf-8')), fast, keep=keep)
                said.append(str(caught.exception))
            self.assertEqual(said[1], said[0])

    def test_a_cut_file_is_refused_not_copied(self):
        data = gzip.compress(save_text(2).encode('utf-8'))
        for cut in (len(data) // 2, len(data) - 4):
            for fast in (False, True):
                with self.assertRaises(EOFError):
                    self.copy(data[:cut], fast)

    def test_a_write_error_is_raised_and_the_threads_end(self):
        import threading
        before = threading.active_count()

        class Full:
            def write(self, data):
                raise OSError(28, 'No space left on device')

            def close(self):
                pass
        save = self.root / 'save.xml.gz'
        save.write_bytes(gzip.compress(save_text(2).encode('utf-8')))
        with self.assertRaises(OSError):
            milestone.one_player(save, self.root / 'out', None, REST, {}, writer=lambda path: Full())
        self.assertEqual(threading.active_count(), before)

    def test_on_by_default_and_off_with_the_runs(self):
        self.assertTrue(milestone.fast_on({}))
        self.assertFalse(milestone.fast_on({milestone.FAST_SWITCH: '0'}))
        with mock.patch.dict(os.environ, {milestone.RUNS_SWITCH: '0'}):
            self.assertFalse(milestone.fast_on({}))

    def test_the_stage_row_says_whether_it_was_taken(self):
        self.assertIn('X4MP_COPY_NATIVE on)', milestone.stage_row(1, 2, True, True, {'fast': 'on'}))
        self.assertIn('; X4MP_COPY_FLIES on: 2 ship(s) keep their place)', milestone.stage_row(1, 2, True, True, {'on': 2}))


if __name__ == '__main__':
    unittest.main()
