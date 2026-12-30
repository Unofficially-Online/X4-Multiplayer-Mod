"""The list of mods with a known problem in multiplayer (src/lockstep/launcher/knownmods.py, known_mods.json; docs/MODS.md):
what an entry may say, which entry holds for an installed mod, the lines on the Host form and in the lobby, and that the list
is never part of a game. Synthetic lists and folders; no X4 runs here."""
import datetime
import json
import os
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_launcher_mods as mod_tests  # noqa: E402
import test_native_gate_lobby_mods as form_tests  # noqa: E402
import test_native_gate_lobby_views as views  # noqa: E402
from lockstep.launcher import knownmods, mods, netplay  # noqa: E402

DAY = datetime.date(2026, 12, 30)
SITE = {'id': 'sitemod', 'name': 'Site Mod', 'class': 'breaks', 'text': "its button 'Go' puts the game out of sync", 'seen': '12'}
FALL = {'id': '3306781107', 'name': 'After the Fall', 'class': 'limits', 'text': 'its map shows for the host only'}


def raw(*entries, number=2026123001, **more):
    return json.dumps({'number': number, 'mods': list(entries), **more}).encode('ascii')


def listed(*entries, **more):
    return knownmods.read(raw(*entries, **more), DAY)


class TheFile(unittest.TestCase):
    def test_the_list_of_this_version_is_whole(self):
        data = json.loads(knownmods.FILE.read_text(encoding='ascii'))
        self.assertEqual([(e.get('id'), knownmods.fault(e)) for e in data['mods'] if knownmods.fault(e)], [])
        found = knownmods.packaged()
        self.assertEqual((found['number'], len(found['mods']), found['left_out']), (data['number'], len(data['mods']), 0))
        self.assertEqual([e['id'] for e in data['mods'] if e['class'] == 'breaks'], ['safe_cheat_panel'])
        self.assertLessEqual(knownmods.FILE.stat().st_size, knownmods.BYTES_MAX)

    def test_one_bad_entry_is_left_out_and_the_others_stay(self):
        bad = [dict(SITE, text=text) for text in (
            'see https://example.com for more', 'see example.com for more', 'a \x1b[31m colour', 'a \\027[icon] picture',
            '{1001,2} of X4', 'two\nlines', 'x' * 111, '', 'an umlaut \u00fc', 'visit WWW example', 'a | pipe', 7, None)]
        bad += [dict(SITE, id=''), dict(SITE, id='a/b'), dict(SITE, id=7), dict(SITE, name='<b>'), dict(SITE, seen='v3 beta'),
                dict(SITE, fixed=3), dict(SITE, **{'class': 'works'}), 'text', None, ['x'], {}]
        for entry in bad:
            self.assertIsNotNone(knownmods.fault(entry), entry)
        found = listed(*bad, FALL)
        self.assertEqual((found['mods'], found['left_out']), ([FALL], len(bad)))
        self.assertEqual(listed(FALL, dict(FALL, text='a second word on it'))['left_out'], 1)   # one entry a mod

    def test_a_malformed_list_is_no_list(self):
        deep = b'[' * 60000
        for data in (None, b'', b'not json', b'[]', b'{}', b'{"number": 2026123001}', b'{"number": 2026123001, "mods": {}}', deep,
                     raw(FALL).replace(b'After', 'Apr\u00e8s'.encode('utf-8')), raw(FALL) + b' ' * knownmods.BYTES_MAX,
                     b'{"number": ' + b'9' * 5000 + b', "mods": []}'):
            self.assertIsNone(knownmods.read(data, DAY), str(data)[:40])

    def test_the_number_is_a_day_that_has_come(self):
        for number in (1, 0, -5, True, '2026123001', 2026133001, 2026023001, 9999999999, 2026123001.5, None):
            self.assertIsNone(knownmods.read(raw(number=number), DAY), number)
        self.assertEqual(listed(number=2027010100)['number'], 2027010100)      # another time zone, a clock a day behind
        self.assertIsNone(knownmods.read(raw(number=2027010200), DAY))
        self.assertIsNone(knownmods.read(raw(number=2099123199), DAY))         # no number that later lists could not pass

    def test_a_missing_file_is_an_empty_list(self):
        self.assertEqual(knownmods.packaged(Path('no') / 'such.json')['mods'], [])


class TheLine(unittest.TestCase):
    def line(self, entry, version='12', ours='0.29.7', **mod):
        return knownmods.line({'folder': 'x', 'id': 'sitemod', 'version': version, 'workshop': '', **mod}, listed(entry), ours)

    def test_the_two_classes(self):
        self.assertEqual(self.line(SITE), "Known problem in multiplayer: its button 'Go' puts the game out of sync.")
        self.assertEqual(self.line(FALL, id='ws_3306781107', workshop='3306781107'),
                         'Works in multiplayer with a limit: its map shows for the host only.')

    def test_a_mod_is_found_by_its_workshop_number_or_its_id_never_by_its_name(self):
        self.assertIsNone(self.line(FALL))
        self.assertIsNone(self.line(FALL, name='After the Fall', folder='3306781107'))
        self.assertIsNotNone(self.line(SITE, id='SiteMod'))
        self.assertIsNone(self.line(SITE, id='', workshop=''))

    def test_a_newer_version_than_the_one_we_saw_says_so(self):
        self.assertEqual(self.line(SITE, '13'), 'Known problem in multiplayer with version 12 (yours is newer, not tried): '
                         "its button 'Go' puts the game out of sync.")
        self.assertIn('Known problem in multiplayer: ', self.line(SITE, '11'))
        self.assertIn('Known problem in multiplayer: ', self.line(SITE, 'beta'))
        limits = dict(SITE, **{'class': 'limits'})
        self.assertIn('Works in multiplayer with a limit in version 12 (yours is newer, not tried): ', self.line(limits, '13'))

    def test_the_line_goes_with_the_version_we_have_played_without_it(self):
        fixed = dict(SITE, fixed='14')
        self.assertIsNotNone(self.line(fixed, '13'))
        self.assertIsNone(self.line(fixed, '14'))
        self.assertIsNone(self.line(fixed, '20'))
        self.assertIsNotNone(self.line(fixed, ''))            # a version nobody can compare: the line stays
        self.assertIsNotNone(self.line(fixed, '14.beta'))
        self.assertIsNotNone(self.line(dict(SITE, fixed='3.15'), '300'))   # X4 writes 3.00 as 300: not the same way of writing
        self.assertIsNone(self.line(dict(SITE, seen='3.1', fixed='3.2'), '3.10'))

    def test_the_line_goes_with_the_x4_online_that_copes_with_the_mod(self):
        coped = {**SITE, 'from': '0.29.8'}
        self.assertIsNotNone(self.line(coped, ours='0.29.7'))
        self.assertIsNotNone(self.line(coped, ours=''))
        self.assertIsNone(self.line(coped, ours='0.29.8'))
        self.assertIsNone(self.line(coped, ours='0.30.0'))


class TheFlow(mod_tests.Fixture):
    def setUp(self):
        super().setUp()
        self.said = []
        self.flow = netplay.Flow.__new__(netplay.Flow)
        self.flow.state, self.flow.log = netplay.State(), self.said.append
        self.flow.backend = mock.Mock()
        self.flow.backend.x4_install.return_value = self.install
        self.flow.show_host_dlcs = lambda: None
        self.flow.known_mods = knownmods.Known(self.said.append, '0.29.7', load=lambda: listed(SITE, FALL))

    def lobby(self, phase='hosting'):
        job = netplay.Job.__new__(netplay.Job)
        job.flow = self.flow
        job.current = lambda: True
        job.show(phase, 'A line')
        return self.flow.state.view()[3].get('known_mods')

    def test_the_host_form_has_the_line_with_the_mods_own_row(self):
        with mock.patch.object(mods, 'chosen', return_value=[]):
            self.flow.show_host_mods()
            rows = {row['folder']: row for row in self.flow.state.view()[3]['host_mods']}
            self.assertEqual(rows['sitemod']['known'], "Known problem in multiplayer: its button 'Go' puts the game out of sync.")
            self.assertEqual(rows['sitemod']['on'], False)
            self.assertIn('with a limit', rows['ws_3306781107']['known'])
            self.flow.known_mods.load = lambda: listed()
            self.flow.show_host_mods()
        self.assertEqual([row for row in self.flow.state.view()[3]['host_mods'] if 'known' in row], [])

    def test_the_lobby_names_the_mod_for_the_host_and_for_a_joiner(self):
        self.assertIsNone(self.lobby())                       # a game without mods: no field, no word in the log
        self.assertEqual(self.said, [])
        local = mods.installed(self.install)
        mods.activate([mods.with_hash(local['sitemod'])])
        want = ["Mod: Site Mod (version 12). Known problem in multiplayer: its button 'Go' puts the game out of sync."]
        for phase in ('hosting', 'waiting', 'waiting'):
            self.assertEqual(self.lobby(phase), want)
        self.assertIsNone(self.lobby('loading'))
        self.assertEqual(self.said, ['netplay: known problems of mods: list 2026123001 with 2 mod(s), in this game: sitemod 12'])
        mods.activate([])
        self.assertIsNone(self.lobby())

    def test_a_game_whose_mods_are_not_listed_says_so_in_the_log_alone(self):
        self.flow.known_mods.load = lambda: listed(FALL, dict(SITE, text='http://x'))
        mods.activate([mods.with_hash(mods.installed(self.install)['sitemod'])])
        self.assertIsNone(self.lobby())
        self.assertEqual(self.said, ['netplay: known problems of mods: list 2026123001 with 1 mod(s) (1 malformed, left out), '
                                     'in this game: none'])

    def test_what_was_worked_out_is_looked_at_once(self):
        """The lobby asks five times a second, and a new list comes from another thread: it may fall between any two looks."""
        looks = []

        class Known(knownmods.Known):
            seen = property(lambda _self: looks.append(1) or (('', ['a line']) if len(looks) == 1 else None), lambda *_a: None)
        self.assertEqual(Known(self.said.append).lobby(), ['a line'])
        self.assertEqual(len(looks), 1)

    def test_three_lines_at_most(self):
        found = [{'folder': f'm{i}', 'id': f'm{i}', 'name': f'Mod {i}', 'version': '1', 'workshop': ''} for i in range(5)]
        self.flow.known_mods.load = lambda: listed(*(dict(SITE, id=f'm{i}') for i in range(5)))
        self.assertEqual(len(self.flow.known_mods.lines(found)), 3)
        self.assertIn('m0 1, m1 1, m2 1, m3 1, m4 1', self.said[-1])

    def test_the_list_is_no_part_of_a_game(self):
        """The record that goes into a session and to every joiner is the same with the mod listed and without."""
        local = mods.installed(self.install)
        entry = mods.with_hash(local['sitemod'])
        records = []
        for entries in ((SITE, FALL), ()):
            self.flow.known_mods = knownmods.Known(self.said.append, '0.29.7', load=lambda entries=entries: listed(*entries))
            records.append((mods.activate([entry]), os.environ[mods.ENV], mods.key(), self.lobby() is None))
        self.assertEqual(records[0][:3], records[1][:3])
        self.assertEqual([row[3] for row in records], [False, True])
        self.assertNotIn('sync', records[0][1])


SAID = "Known problem in multiplayer: its button 'Go' puts the game out of sync."
MODS = [{'folder': 'sitemod', 'label': 'Site Mod (version 12)', 'on': False, 'workshop': '', 'known': SAID},
        {'folder': 'other', 'label': 'Other Mod (version 1)', 'on': True, 'workshop': ''}]
LOBBY = ['Mod: Site Mod (version 12). ' + SAID]


@unittest.skipUnless(views.LuaRuntime, 'needs lupa (LuaJIT)')
class ThePage(form_tests.NativeForm):
    def test_the_line_stands_under_its_mod_and_the_button_works_as_ever(self):
        lua, g = self.start()
        drawn = self.show(lua, g, form_tests.state(MODS))
        self.clean(g)
        self.assertNotIn(SAID, drawn.texts())                  # the short list has only the mods that are On
        drawn.press('Add a mod ...')
        drawn = self.show(lua, g, form_tests.state(MODS))
        self.clean(g)
        texts = drawn.texts()
        self.assertEqual(texts.count(SAID), 1)
        self.assertLess(texts.index('Mod: Site Mod (version 12)'), texts.index(SAID))
        self.assertLess(texts.index(SAID), texts.index('Mod: Other Mod (version 1)'))
        self.mod_buttons(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'MOD|sitemod|on')

    def test_the_lobby_shows_it_to_the_host_and_to_who_waits(self):
        lua, g = self.start()
        waiting = dict(views.preview('waiting'), known_mods=LOBBY)
        for number, state in enumerate((waiting, dict(waiting, phase='hosting', host=True, slot=None))):
            drawn = self.show(lua, g, views.state_of(state, number + 1))
            self.clean(g)
            self.assertEqual(drawn.texts().count(LOBBY[0]), 1)
        drawn = self.show(lua, g, views.state_of(views.preview('waiting'), 9))
        self.assertEqual([t for t in drawn.texts() if 'multiplayer:' in t], [])


@unittest.skipUnless(views.LuaRuntime, 'needs lupa (LuaJIT)')
class TheRows(form_tests.RowsForm):
    def test_the_rows_of_the_older_form(self):
        lua, g = self.start()
        self.show_rows(lua, g, form_tests.state(MODS))
        self.row(g, 'x4lan_lobby_modsadd').callback()
        self.show_rows(lua, g, form_tests.state(MODS))
        ids = self.ids(g)
        at = ids.index('x4lan_lobby_mod_sitemod')
        self.assertTrue(ids[at + 1].startswith('x4lan_lobby_modknown'))
        self.assertEqual(self.row(g, ids[at + 1]).name, SAID)
        self.assertEqual(len([i for i in ids if i.startswith('x4lan_lobby_modknown')]), 1)
        self.show_rows(lua, g, views.state_of(dict(views.preview('waiting'), known_mods=LOBBY), 5))
        self.assertEqual(self.row(g, 'x4lan_lobby_known1').name, LOBBY[0])


# The harnesses' own tests run in their modules; these classes run only the tests above.
for _class in (ThePage, TheRows):
    for _name in [n for n in dir(_class) if n.startswith('test_') and n not in vars(_class)]:
        setattr(_class, _name, None)


if __name__ == '__main__':
    unittest.main()
