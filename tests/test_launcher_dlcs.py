"""The DLC packs a host turns off for a new game (src/lockstep/launcher/dlcs.py; docs/NETPLAY.md "Same DLCs"): the choice
and its locks, the new game made without them (view, profile, kept sessions, the lobby's list, the Start list), and every
other game - a saved one, a joined one, a Resync - going by its own list. Synthetic folders only; no X4 runs here."""
import gzip
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import dlcs, extension, game, gamedata, mods, nethost, netjoin, netkit, netlobby, netplay, profile  # noqa: E402

PACKS = ('ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02')
MINI = ('ego_dlc_mini_01', 'ego_dlc_mini_02')


def pack(root, name, needs=''):
    folder = Path(root) / 'extensions' / name
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'content.xml').write_text(f'<content id="{name}" version="900" name="x"><dependency version="750" />{needs}'
                                        '</content>', encoding='utf-8')
    return folder


def save_with(path, *names):
    rows = ''.join(f'<patch extension="{name}" version="900" name="x"/>' for name in names)
    path.write_bytes(gzip.compress(f'<?xml version="1.0"?><savegame><info><patches>{rows}</patches></info>'.encode()))
    return path


class Case(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.install = self.root / 'X4'
        for name in PACKS:
            pack(self.install, name)
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (dlcs.ENV, mods.ENV, game.EXTRA_ENV):
            os.environ.pop(name, None)
        self.settings = {}
        for name, stand_in in (('read_settings', lambda local=None: dict(self.settings)),
                               ('write_settings', lambda data, local=None: self.settings.update(data))):
            patch = mock.patch.object(game, name, stand_in)
            patch.start()
            self.addCleanup(patch.stop)
        mods.no_game()
        self.addCleanup(mods.no_game)
        self.installed = game.installed_dlcs(self.install)


class Choice(Case):
    def test_kept_and_active(self):
        self.assertEqual((dlcs.chosen(), dlcs.off(), dlcs.key()), ((), (), ''))
        dlcs.choose(dlcs.toggled(dlcs.chosen(), 'ego_dlc_mini_02', False))
        dlcs.choose(dlcs.toggled(dlcs.chosen(), 'ego_dlc_mini_01', False))
        self.assertEqual(self.settings[dlcs.SETTING], list(MINI))
        self.assertEqual(dlcs.off(), ())                       # kept, and not active before a game is made
        dlcs.activate(dlcs.chosen())
        self.assertEqual(dlcs.off(), MINI)
        self.assertEqual(sorted(dlcs.of_new_game(self.installed)), ['ego_dlc_boron'])
        self.assertEqual(dlcs.left_out(self.installed), MINI)
        self.assertEqual(sorted(game.installed_dlcs(self.install)), sorted(PACKS))   # this PC still has them
        self.assertEqual(dlcs.choose(dlcs.toggled(dlcs.chosen(), 'ego_dlc_mini_01', True)), ('ego_dlc_mini_02',))

    def test_a_pack_another_one_or_a_mod_needs_stays_on(self):
        pack(self.install, 'ego_dlc_mini_02', '<dependency id="ego_dlc_mini_01" version="100" optional="false" />'
             '<dependency id="ego_dlc_boron" version="100" optional="true" />')
        can, refused = dlcs.allowed(['ego_dlc_mini_01', 'ego_dlc_boron'], self.install, self.installed)
        self.assertEqual((can, refused), (('ego_dlc_boron',), {'ego_dlc_mini_01': 'Envoy Pack needs it.'}))
        self.assertEqual(dlcs.allowed(MINI, self.install, self.installed), (MINI, {}))   # both off: neither is needed
        mod = pack(self.root / 'mods', 'mymod', '<dependency id="ego_dlc_boron" version="100"/>')
        can, refused = dlcs.allowed(PACKS, self.install, self.installed, [('My Mod', mod)])
        self.assertEqual((can, refused), (MINI, {'ego_dlc_boron': 'The mod My Mod needs it.'}))
        rows = {row['id']: row for row in dlcs.page_rows(self.install, self.installed, PACKS, [('My Mod', mod)])}
        self.assertEqual([rows[name]['on'] for name in PACKS], [True, False, False])
        self.assertEqual(rows['ego_dlc_boron']['why'], 'The mod My Mod needs it.')
        self.assertNotIn('why', rows['ego_dlc_mini_01'])

    def test_the_starts_that_live_in_a_pack(self):
        def starts(folder, *ids):
            path = self.root / 'tree' / folder / 'libraries' / 'gamestarts.xml'
            path.parent.mkdir(parents=True)
            path.write_text('<gamestarts>' + ''.join(f'<gamestart id="{sid}" image="x">' for sid in ids) + '</gamestarts>')
        starts('base', 'start_discover')
        starts('ego_dlc_mini_01', 'start_hyperion', 'start_discover')
        self.assertEqual(dlcs.start_packs(self.root / 'tree'), {'start_hyperion': 'ego_dlc_mini_01'})
        # X4 9.00's base game lists a pack's start too, with the pack's name in it (31 Dec: so no row on the page had its pack)
        base = self.root / 'tree/base/libraries/gamestarts.xml'
        base.write_text('<gamestarts><gamestart id="start_hyperion"><extension id="ego_dlc_mini_01"><source type="gog" /></extension></gamestart>'
                        '<gamestart id="start_discover" /></gamestarts>')
        self.assertEqual(dlcs.start_packs(self.root / 'tree'), {'start_hyperion': 'ego_dlc_mini_01'})


    def test_a_save_leaves_out_exactly_what_it_was_made_without(self):
        used = {'ego_dlc_boron': '900'}
        for form in ((), MINI, ('ego_dlc_boron',)):
            dlcs.activate(form)
            self.assertEqual(dlcs.for_save(used, self.installed), MINI)
        self.assertEqual(dlcs.for_save(dict(self.installed), self.installed), ())
        dlcs.activate(MINI)
        self.assertEqual(dlcs.for_save(None, self.installed), ())   # a save that names none: as before the rows
        with mock.patch.object(gamedata, 'STOCK_EXTENSIONS', PACKS):
            dlcs.for_save(used, self.installed)
            self.assertEqual([ext for ext, _ in gamedata.layers(self.install)], ['ego_dlc_boron'])   # nor its starts


class NewGame(Case):
    def test_the_game_data_and_the_keys_of_a_new_game(self):
        with mock.patch.object(gamedata, 'STOCK_EXTENSIONS', PACKS):
            self.assertEqual([ext for ext, _ in gamedata.layers(self.install)], list(PACKS))
            whole = netkit.host_session_key(mock.Mock(gate_dll=None), 2, 'coop', 'x4ep1_gamestart_discover')
            dlcs.activate(MINI)
            self.assertEqual([ext for ext, _ in gamedata.layers(self.install)], ['ego_dlc_boron'])
        without = netkit.host_session_key(mock.Mock(gate_dll=None), 2, 'coop', 'x4ep1_gamestart_discover')
        self.assertEqual(without, whole.replace('-2p-', f'-2p-d{dlcs.key()}-', 1))
        self.assertNotEqual(without, whole)
        kit = mock.Mock(sessions=self.root)
        self.assertIn(f'd{dlcs.key()}', netkit.template_folder(kit, 'x4ep1_gamestart_discover').name)

    def test_a_kept_session_is_reused_only_with_the_same_packs(self):
        with_all, without = save_with(self.root / 'a.xml.gz', *PACKS), save_with(self.root / 'b.xml.gz', 'ego_dlc_boron')
        self.assertEqual([netkit.dlc_differs(save, self.install) for save in (with_all, without)], [False, True])
        dlcs.activate(MINI)
        self.assertEqual([netkit.dlc_differs(save, self.install) for save in (with_all, without)], [True, False])

    def test_the_lobbys_list_names_the_games_packs(self):
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.flow, job.request = mock.Mock(config=mock.Mock(release='r', mode='coop')), mock.Mock(mode='coop')
        job.flow.backend.installed_dlcs.return_value = dict(self.installed)
        dlcs.activate(MINI)
        with mock.patch.object(game, 'local_build', lambda: None):
            self.assertEqual(sorted(job.build_manifest(2, (), 'x4ep1_gamestart_discover', False)['dlcs']), ['ego_dlc_boron'])


class Page(Case):
    """The page's X4 (netlobby.LobbyGame): the new game is made and hosted in it, and no Resync starts it again."""

    def page(self, *loaded):
        page = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
        page.install, page.view, page.log = self.install, self.root / 'view', lambda text: None
        for name in loaded:
            pack(page.view, name)
        return page

    def test_the_pages_x4_starts_without_the_packs_that_are_off(self):
        page = self.page('ego_dlc_boron')
        self.assertEqual(page.leave_out(netlobby.Form()), ())
        self.assertEqual(page.other_dlcs(), 'this X4 runs without Hyperion Pack, Envoy Pack')
        dlcs.activate(MINI)
        self.assertEqual(page.leave_out(netlobby.Form()), MINI)
        self.assertIsNone(page.other_dlcs())                   # it makes the new game itself
        self.assertEqual(self.page(*PACKS).other_dlcs(), 'this X4 runs with Hyperion Pack, Envoy Pack')

    def test_a_game_goes_by_its_save_whatever_the_form_says(self):
        page, save = self.page('ego_dlc_boron'), save_with(self.root / 'b.xml.gz', 'ego_dlc_boron')
        form = netlobby.Form(self.root, save, 2)
        for choice in (MINI, (), ('ego_dlc_boron',)):          # the host changes the rows between two Resyncs
            dlcs.activate(choice)
            self.assertEqual(page.leave_out(form), MINI)
        whole = netlobby.Form(self.root, save_with(self.root / 'a.xml.gz', *PACKS), 2)
        dlcs.activate(MINI)
        self.assertEqual(page.leave_out(whole), ())


class ExtensionsPage(Case):
    """X4's own Extensions page in X4 Online's X4: a press there is the host's choice for the next new game."""
    ID = profile.PLAYER_PROFILE

    def setUp(self):
        super().setUp()
        self.documents = self.root / 'documents'
        for target, stand_in in (('documents', lambda: self.documents), ('refuse_in_use', lambda *a, **k: None),
                                 ('check_documents', lambda *a, **k: None)):
            patch = mock.patch.object(profile, target, stand_in)
            patch.start()
            self.addCleanup(patch.stop)
        os.environ['X4LS_OWN_SETTINGS'] = '0'                  # the player's own settings are not this test's
        self.folder = self.documents / str(self.ID)

    def start(self, on=PACKS, off=(), own=profile.FIND_OWN):
        """A launcher makes the profile anew and X4 runs in it."""
        profile.prepare(self.ID, [*on, extension.EXTENSION_ID], own=own, disabled=off)
        (self.folder / 'x4ls-c1.log').write_text('X4', encoding='utf-8')

    def press(self, name, on):
        """As X4 9.00 (634655) writes it at the press: every row in its place, only that pack's word another, in lines."""
        path = self.folder / 'content.xml'
        rows = re.findall(r'<extension id="([^"]+)" enabled="(true|false)" ?/>', path.read_text(encoding='utf-8'))
        self.assertIn((name, 'false' if on else 'true'), rows)
        words = {**dict(rows), name: 'true' if on else 'false'}
        path.write_text('<?xml version="1.0" encoding="utf-8"?>\n<content>\n' + ''.join(
            f'  <extension id="{pack}" enabled="{words[pack]}"/>\n' for pack, _ in rows) + '</content>', encoding='utf-8')

    def test_off_there_and_started_again_is_off_and_on_again_is_on(self):
        self.start()
        self.assertEqual(dlcs.look(self.ID), [])
        for name in MINI:
            self.press(name, False)
        self.start()                                           # nobody looked before the profile is made anew
        self.assertEqual(dlcs.chosen(), MINI)
        self.assertEqual(dlcs.look(self.ID), [])               # what the launcher wrote is no press
        self.assertEqual(dlcs.chosen(), MINI)
        self.start(['ego_dlc_boron'], MINI)                    # X4 as it runs then: two packs off, and still in its list
        self.assertEqual(dlcs.look(self.ID), [])
        self.press('ego_dlc_mini_01', True)
        said = []
        self.assertEqual(dlcs.look(self.ID, said.append), [('ego_dlc_mini_01', True)])
        self.assertEqual(said, ["X4's Extensions page, for the next new game hosted here: Hyperion Pack on"])
        self.assertEqual(dlcs.chosen(), ('ego_dlc_mini_02',))

    def test_the_newest_press_counts_wherever_it_was_made(self):
        self.start()
        self.press('ego_dlc_mini_01', False)
        dlcs.look(self.ID)
        dlcs.choose(dlcs.toggled(dlcs.chosen(), 'ego_dlc_mini_01', True))    # the Host form, afterwards
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], ()))      # the old press does not come back
        self.start()
        self.assertEqual(dlcs.chosen(), ())
        self.press('ego_dlc_mini_01', False)
        self.assertEqual(dlcs.look(self.ID), [('ego_dlc_mini_01', False)])
        self.press('ego_dlc_mini_01', True)                    # pressed twice on the page
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([('ego_dlc_mini_01', True)], ()))

    def test_a_game_made_without_a_pack_is_no_choice(self):
        self.start(['ego_dlc_boron'], MINI)                    # a friend's game or an old save; also an older version's file
        self.settings.clear()
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], ()))
        dlcs.choose(MINI)
        self.start()                                           # a save made WITH the packs, while the choice is off
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], MINI))
        self.start()
        self.assertEqual(dlcs.chosen(), MINI)                  # it still stands for the next new game

    def test_set_to_defaults_turns_every_pack_on_once(self):
        dlcs.choose(MINI)
        self.start(['ego_dlc_boron'], MINI)
        (self.folder / 'content.xml').unlink()                 # X4's button
        self.assertEqual(dlcs.look(self.ID), [(name, True) for name in MINI])
        dlcs.choose(('ego_dlc_mini_01',))                      # and then the Host form
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], ('ego_dlc_mini_01',)))

    def test_our_own_wipe_is_not_the_defaults_button(self):
        """The ended X4 still holds its log: content.xml is gone and the log is there, while the page's thread looks."""
        dlcs.choose(MINI)
        self.start(['ego_dlc_boron'], MINI)
        looks, clear = [], profile.clear_profile

        def held(path, keep=None, fail=False):
            (Path(path) / 'content.xml').unlink()
            looks.append(dlcs.look(self.ID))
            if fail:
                raise OSError('the log is held')
            return clear(path, keep=keep)
        with mock.patch.object(profile, 'clear_profile', held):
            self.start(['ego_dlc_boron'], MINI)
        self.assertEqual((looks, dlcs.chosen()), ([[]], MINI))
        self.press('ego_dlc_mini_01', True)                    # the profile is made: a press counts again
        self.assertEqual(dlcs.look(self.ID), [('ego_dlc_mini_01', True)])
        with mock.patch.object(profile, 'clear_profile', lambda path, keep=None: held(path, keep, fail=True)):
            with self.assertRaises(SystemExit):
                self.start(['ego_dlc_boron'], MINI)
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], ('ego_dlc_mini_02',)))   # that start failed
        self.start(['ego_dlc_boron'], MINI)
        self.assertEqual(dlcs.chosen(), ('ego_dlc_mini_02',))

    def test_linux_takes_every_word_of_create_view(self):
        """linuxplat.install puts its own function in game.create_view's place: a word it does not know ends the X4 start."""
        import ast
        import inspect
        from lockstep.launcher import linuxplat
        tree = ast.parse(Path(linuxplat.__file__).read_text(encoding='utf-8'))
        theirs = [node for node in ast.walk(tree) if isinstance(node, ast.FunctionDef) and node.name == 'create_view']
        self.assertEqual(len(theirs), 1)
        words = list(inspect.signature(game.create_view).parameters)
        self.assertEqual([arg.arg for arg in theirs[0].args.args][2:], words[2:])
        self.assertIn('turned_off', linuxplat.REPLACED[('game', 'create_view')])

    def test_no_press_is_read_from_half_a_file_or_a_pack_no_client_runs(self):
        self.start()
        path = self.folder / 'content.xml'
        whole = path.read_text(encoding='utf-8')
        path.write_text(whole.replace('</content>', '')[:-40], encoding='utf-8')
        self.assertEqual(dlcs.look(self.ID), [])
        path.write_text(whole.replace('ego_dlc_ventures" enabled="false', 'ego_dlc_ventures" enabled="true'), encoding='utf-8')
        self.assertEqual((dlcs.look(self.ID), dlcs.chosen()), ([], ()))

    def test_a_test_seat_neither_reads_nor_changes_the_choice(self):
        self.start(own=None)
        self.press('ego_dlc_mini_01', False)
        self.start(own=None)
        self.assertEqual(self.settings, {})
        self.assertEqual((dlcs.counts(None), dlcs.counts(profile.FIND_OWN)), (False, True))

    def test_a_pack_that_is_off_is_in_x4s_list_by_name_only(self):
        for name in PACKS:
            (self.install / 'extensions' / name / 'ext_01.cat').write_bytes(b'x')
        (self.install / 'X4.exe').write_bytes(b'x')
        view = self.root / 'view'
        dlcs.choose(('ego_dlc_mini_01',))
        listed = dlcs.shown_off(MINI)
        self.assertEqual(listed, ('ego_dlc_mini_01',))         # the other one is left out for another reason: not there
        links = []

        def junction(target, link):
            links.append(Path(link).name)
            pack(view, Path(link).name)
        game.create_view(self.install, view, junction, leave_out=MINI, turned_off=listed)
        self.assertEqual(sorted(p.name for p in (view / 'extensions').iterdir()), ['ego_dlc_boron', 'ego_dlc_mini_01'])
        self.assertEqual(links, ['ego_dlc_boron'])
        self.assertEqual([p.name for p in (view / 'extensions' / 'ego_dlc_mini_01').iterdir()], ['content.xml'])
        self.assertEqual(sorted(game.installed_dlcs(view)), ['ego_dlc_boron'])      # nobody counts it as a pack this X4 runs
        self.assertEqual(game.dlc_ids(view), ['ego_dlc_boron'])
        self.assertEqual(mods.view_extensions(view), ['ego_dlc_boron'])
        self.assertEqual([spec.split(':')[0] for spec in mods.view_extension_specs(view)], ['ego_dlc_boron'])
        with mock.patch.object(gamedata, 'STOCK_EXTENSIONS', PACKS):
            self.assertEqual([ext for ext, _ in gamedata.layers(view)], ['ego_dlc_boron'])
        text = profile.content_xml(game.dlc_ids(view), disabled=MINI)
        self.assertIn('<extension id="ego_dlc_mini_01" enabled="false" />', text)
        game.remove_view(view)
        self.assertTrue((self.install / 'extensions/ego_dlc_mini_01/ext_01.cat').is_file())

    def test_the_host_form_follows_a_press_while_x4_is_open(self):
        flow = Flow.flow(self)
        flow.x4_page_seen, flow.x4_page_at = None, 0.0
        flow.backend.x4_page.return_value = self.ID
        self.start()
        flow.watch_x4_page()                                   # the first look is the start's (first_host_mods)
        self.assertIsNone(flow.x4_page_seen)
        flow.read_x4_page()
        self.press('ego_dlc_mini_02', False)
        os.utime(self.folder / 'content.xml', ns=(1, 1))
        with mock.patch.object(netplay.threading, 'Thread', lambda target, **kw: mock.Mock(start=target)):
            flow._read_host_starts_again = lambda: None
            flow.watch_x4_page()
        rows = {row['id']: row['on'] for row in flow.state.view()[3]['host_dlcs']}
        self.assertEqual(rows, {'ego_dlc_boron': True, 'ego_dlc_mini_01': True, 'ego_dlc_mini_02': False})


class Flow(Case):
    def flow(self):
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state, flow.said = netplay.State(), []
        flow.log = flow.said.append
        flow.backend = mock.Mock()
        flow.backend.x4_install.return_value = self.install
        flow.backend.installed_dlcs.return_value = dict(self.installed)
        flow.host_starts = None
        flow.read_host_starts = lambda: ([], {})
        flow.show_host_starts = lambda rows=None, expected=None: None
        return flow

    def test_the_request(self):
        request = netplay.parse_request('DLC|ego_dlc_mini_01|off')
        self.assertEqual((request.kind, request.text, request.on), ('DLC', 'ego_dlc_mini_01', False))
        self.assertEqual(netplay.request_text(request), 'DLC|ego_dlc_mini_01|off')
        for bad in ('DLC|ego_dlc_mini_01', 'DLC|../x|off', 'DLC|sitemod|off', 'DLC|ego_dlc_mini_01|maybe'):
            self.assertIsNone(netplay.parse_request(bad))

    def test_a_press_is_kept_and_a_host_makes_the_game_without(self):
        flow = self.flow()
        flow.toggle_host_dlc('ego_dlc_mini_01', False)
        flow.toggle_host_dlc('ego_dlc_mini_02', False)
        worker = flow._mods_worker
        if worker is not None:
            worker.join(20)
        rows = flow.state.view()[3]['host_dlcs']
        self.assertEqual([(row['id'], row['on']) for row in rows], [('ego_dlc_boron', True), *((name, False) for name in MINI)])
        flow.activate_host_mods()                              # HOST: every way to a new game asks here
        self.assertEqual(dlcs.off(), MINI)
        self.assertIn('netplay: this new game is made without Hyperion Pack, Envoy Pack', flow.said)

    def test_a_continue_and_a_join_do_not_go_by_the_hosts_rows(self):
        flow = self.flow()
        dlcs.choose(MINI)
        flow.activate_host_mods()
        whole = save_with(self.root / 'a.xml.gz', *PACKS)
        flow.activate_saved_mods({'save': whole, 'mods': []})
        self.assertEqual(dlcs.off(), ())
        flow.activate_host_dlcs(beside=True)                   # the form's thread, late: this game has its own list
        self.assertEqual(dlcs.off(), ())
        dlcs.choose(())                                        # every pack on again, and a game made without two goes on
        reads = []
        flow.refresh_host_starts = lambda: reads.append(dlcs.off())
        without = {'save': save_with(self.root / 'b.xml.gz', 'ego_dlc_boron'), 'mods': []}
        flow.activate_saved_mods(without)
        self.assertEqual((dlcs.off(), reads), (MINI, [MINI]))  # its data and its starts are the ones its X4 runs
        flow.activate_saved_mods(without)
        self.assertEqual(len(reads), 1)                        # its next Resync: nothing is read again
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = mock.Mock()
        job._check_and_activate_mods([])
        self.assertEqual(dlcs.off(), ())


if __name__ == '__main__':
    unittest.main()
