"""x4ls cleanup never follows a link, and the DLC sets of a save and an installation (src/lockstep/launcher/game.py,
profile.py, hotjoin.py). The junction cases make real NTFS junctions on Windows (symlinks off Windows); they emulate a
Python before 3.12, where Path.is_junction is missing and is_symlink is False for a junction."""
import gzip
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, hotjoin, profile  # noqa: E402


def directory_link(target, link):
    if os.name == 'nt':
        game._junction(target, link)       # a real junction: symlinks need a privilege on Windows
    else:
        os.symlink(target, link, target_is_directory=True)


def without_is_junction():
    """Path as on Python 3.10/3.11: no is_junction at all."""
    return mock.patch.object(Path, 'is_junction', new=property(lambda self: (_ for _ in ()).throw(AttributeError())),
                             create=True)


class LinksAreNeverEntered(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.install = self.root / 'game'
        (self.install / 'extensions/ego_dlc_split').mkdir(parents=True)
        (self.install / 'extensions/ego_dlc_split/content.xml').write_text('<content id="ego_dlc_split" version="900"/>')
        (self.install / 'aiscripts').mkdir()
        (self.install / 'aiscripts/keep.xml').write_text('k')
        (self.install / 'X4.exe').write_text('exe')

    def tearDown(self):
        self.tmp.cleanup()

    def assert_install_whole(self):
        self.assertEqual((self.install / 'aiscripts/keep.xml').read_text(), 'k')
        self.assertTrue((self.install / 'X4.exe').is_file())
        self.assertTrue((self.install / 'extensions/ego_dlc_split/content.xml').is_file())

    def test_a_view_is_removed_without_entering_its_links_on_any_python(self):
        view = game.create_view(self.install, self.root / 'lanes/c1', junction=directory_link)
        self.assertTrue(game.is_link_or_reparse(view / 'aiscripts'))
        self.assertTrue(game.is_link_or_reparse(view / 'extensions/ego_dlc_split'))
        self.assertFalse(game.is_link_or_reparse(view / 'extensions'))   # a real folder of the view
        with without_is_junction(), mock.patch.object(Path, 'is_symlink', lambda self: False):
            game.remove_view(view)
        self.assertFalse(view.exists())
        self.assert_install_whole()

    def test_a_view_whose_removal_failed_can_be_removed_later(self):
        # A file an X4 still holds (6 Dec: the gate DLL), then the folder itself (its working folder): still a view each time.
        view = game.create_view(self.install, self.root / 'lanes/c1', junction=directory_link)
        (view / 'x4lan_gate_64.dll').write_text('dll')
        unlink, rmdir = os.unlink, os.rmdir

        def held(path, *a, **k):
            if Path(path).name == 'x4lan_gate_64.dll':
                raise PermissionError(13, 'in use', str(path))
            return unlink(path, *a, **k)

        def held_folder(path, *a, **k):
            if Path(path) == view:
                raise PermissionError(13, 'in use', str(path))
            return rmdir(path, *a, **k)

        for patch in (mock.patch.object(os, 'unlink', held), mock.patch.object(os, 'rmdir', held_folder)):
            # no other X4 on this PC, whatever plays beside the tests: with one the held file is set aside (game._set_aside)
            with patch, mock.patch.object(game, 'x4_executables', return_value=[]), self.assertRaises(PermissionError):
                game.remove_view(view)
            self.assertTrue((view / game.MARKER).is_file())
        game.remove_view(view)
        self.assertFalse(view.exists())
        self.assert_install_whole()

    def test_a_link_to_a_view_is_not_removed(self):
        view = game.create_view(self.install, self.root / 'lanes/c1', junction=directory_link)
        link = self.root / 'lanes/c1-link'
        directory_link(view, link)
        with self.assertRaisesRegex(SystemExit, 'is a link'):
            game.remove_view(link)
        self.assertTrue((view / game.MARKER).is_file())
        game.remove_view(view)
        self.assert_install_whole()

    def test_a_missing_path_is_no_link(self):
        self.assertFalse(game.is_link_or_reparse(self.root / 'nothing'))
        self.assertFalse(game.is_link_or_reparse(self.install / 'X4.exe'))

    def test_a_profile_slot_that_is_a_link_is_refused(self):
        documents = self.root / 'Documents'
        documents.mkdir()
        directory_link(self.install, documents / str(profile.PROFILES[0]))
        with self.assertRaisesRegex(SystemExit, 'is a link'):
            profile.profile_dir(profile.PROFILES[0], documents)
        self.assertEqual(profile.profile_dir(profile.PROFILES[1], documents), documents / str(profile.PROFILES[1]))

    def test_join_files_are_not_deleted_through_a_link(self):
        save = self.root / 'save'
        save.mkdir()
        outside = self.root / 'elsewhere'
        outside.mkdir()
        (outside / 'j600.xml.gz').write_bytes(b'keep')
        directory_link(outside, save / 'mpjoin')
        hotjoin.remove_join_files({2: save})
        self.assertEqual((outside / 'j600.xml.gz').read_bytes(), b'keep')
        own = self.root / 'save2'
        (own / 'mpjoin').mkdir(parents=True)
        (own / 'mpjoin/j600.xml.gz').write_bytes(b'gone')
        (own / 'mpjoin/notes.txt').write_bytes(b'not a join file')
        hotjoin.remove_join_files({3: own})
        self.assertFalse((own / 'mpjoin/j600.xml.gz').exists())
        self.assertTrue((own / 'mpjoin/notes.txt').exists())


SAVE_HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n<save name="x" date="1"/>\n'
             '<game id="X4" version="900" build="611726" start="x4ep1_gamestart_discover"/>\n<patches>\n'
             '<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
             '<patch extension="ego_dlc_boron" version="900" name="Kingdom End"/>\n'
             '<patch extension="some_mod" version="3" name="A mod"/>\n<history>\n'
             '<patch extension="ego_dlc_terran" version="900" name="Cradle of Humanity"/>\n</history>\n</patches>\n'
             '</info>\n<universe>\n')


def save_text(patches_rows=None):
    return SAVE_HEAD if patches_rows is None else SAVE_HEAD.replace(SAVE_HEAD[SAVE_HEAD.index('<patch '):SAVE_HEAD.index('<history>')], patches_rows)


class DlcSets(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def only_ventures_left_out(self):
        """game.NOT_IN_VIEWS without the PC's X4LS_DLC_OFF, for this test (start/addCleanup: Python 3.10 has no
        enterContext, and ci.yml runs this file on 3.10)."""
        patch = mock.patch.object(game, 'NOT_IN_VIEWS', frozenset({'ego_dlc_ventures'}))
        patch.start()
        self.addCleanup(patch.stop)

    def test_a_saves_dlcs_are_its_patches_without_the_history_and_without_mods(self):
        compressed = self.root / 'session-save.xml.gz'
        with gzip.open(compressed, 'wt', encoding='utf-8') as out:
            out.write(SAVE_HEAD + '<component/>' * 1000 + '\n</universe>\n</savegame>\n')
        self.assertEqual(game.save_dlcs(compressed), {'ego_dlc_split': '900', 'ego_dlc_boron': '900'})
        plain = self.root / 'plain.xml'
        plain.write_text(SAVE_HEAD, encoding='utf-8')
        self.assertEqual(game.save_dlcs(plain), {'ego_dlc_split': '900', 'ego_dlc_boron': '900'})
        no_dlc = self.root / 'no-dlc.xml.gz'
        with gzip.open(no_dlc, 'wt', encoding='utf-8') as out:
            out.write(save_text('<patch extension="some_mod" version="3" name="A mod"/>\n'))
        self.assertEqual(game.save_dlcs(no_dlc), {})          # a world of the base game only
        bare = self.root / 'bare.xml.gz'                      # as X4 writes it with no DLC and no mod: no <patches> at all
        with gzip.open(bare, 'wt', encoding='utf-8') as out:
            out.write('<?xml version="1.0"?>\n<savegame>\n<info>\n<save name="s"/>\n</info>\n<universe>\n<patches/>\n')
        self.assertEqual(game.save_dlcs(bare), {})

    def test_what_is_not_an_x4_save_names_no_dlcs(self):
        for name, data in (('fake.xml.gz', b'SAVE-1'), ('cut.xml.gz', gzip.compress(SAVE_HEAD.encode())[:40]),
                           ('other.xml', b'<?xml version="1.0"?><root><patches/></root>'),
                           ('nopatches.xml.gz', gzip.compress(b'<?xml version="1.0"?>\n<savegame>\n<info>\n'))):
            (self.root / name).write_bytes(data)
            self.assertIsNone(game.save_dlcs(self.root / name), name)
        self.assertIsNone(game.save_dlcs(self.root / 'missing.xml.gz'))

    def test_installed_dlcs_are_the_dlc_folders_with_a_content_xml(self):
        extensions = self.root / 'game/extensions'
        for name, content in (('ego_dlc_split', '<?xml version="1.0"?>\n<content id="ego_dlc_split" version="900" '
                                                'name="Split Vendetta" save="1">\n<text/>\n</content>'),
                              ('ego_dlc_boron', '<content id="ego_dlc_boron" name="Kingdom End">'),
                              ('ego_dlc_pirate', None),         # a folder Steam left behind: no extension to X4
                              ('some_mod', '<content id="some_mod" version="3">')):
            (extensions / name).mkdir(parents=True)
            if content is not None:
                (extensions / name / 'content.xml').write_text(content, encoding='utf-8')
        self.assertEqual(game.installed_dlcs(self.root / 'game'), {'ego_dlc_boron': '', 'ego_dlc_split': '900'})
        self.assertEqual(game.installed_dlcs(self.root / 'no-game'), {})

    def test_ventures_is_in_no_view_no_dlc_set_and_off_in_every_profile(self):
        """ego_dlc_ventures (X4's online seasons): only some PCs have it and a save names it in its history only, so no
        client runs it (live 1 Dec 2026: a session made on a PC with it was apart from step 1 against PCs without it)."""
        extensions = self.root / 'game/extensions'
        for name in ('ego_dlc_split', 'ego_dlc_ventures'):
            (extensions / name).mkdir(parents=True)
            (extensions / name / 'content.xml').write_text(f'<content id="{name}" version="900">', encoding='utf-8')
        self.assertEqual(game.installed_dlcs(self.root / 'game'), {'ego_dlc_split': '900'})
        (self.root / 'game/X4.exe').write_text('exe')
        links = []
        view = game.create_view(self.root / 'game', self.root / 'lanes/c1', junction=lambda target, link: (links.append(link.name), link.mkdir()))
        self.assertNotIn('ego_dlc_ventures', links)
        self.assertEqual(game.dlc_ids(view), ['ego_dlc_split'])
        save = self.root / 'ventures.xml'
        save.write_text(save_text('<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
                                  '<patch extension="ego_dlc_ventures" version="127" name="Multiverse Team Seasons"/>\n'), encoding='utf-8')
        self.assertEqual(game.save_dlcs(save), {'ego_dlc_split': '900'})
        content = profile.content_xml(['ego_dlc_split', 'ego_dlc_ventures', 'x4_lan_lab'])
        self.assertIn('<extension id="ego_dlc_split" enabled="true" />', content)
        self.assertIn('<extension id="x4_lan_lab" enabled="true" />', content)
        self.assertIn('<extension id="ego_dlc_ventures" enabled="false" />', content)
        self.assertNotIn('<extension id="ego_dlc_ventures" enabled="true" />', content)

    def test_a_session_runs_the_dlcs_its_save_was_made_with(self):
        """Live 4 Dec 2026: a save made with X4LS_DLC_OFF=ego_dlc_mini_01,ego_dlc_mini_02, continued where both are
        installed: X4 made their sectors at the load, and a station being built there split the clients from tick 1."""
        self.only_ventures_left_out()   # no X4LS_DLC_OFF of the PC
        extensions = self.root / 'game/extensions'
        for name in ('ego_dlc_split', 'ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02'):
            (extensions / name).mkdir(parents=True)
            (extensions / name / 'content.xml').write_text(f'<content id="{name}" version="900">', encoding='utf-8')
        (self.root / 'game/X4.exe').write_text('exe')
        save = self.root / 'without-minis.xml'
        save.write_text(save_text('<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
                                  '<patch extension="ego_dlc_boron" version="900" name="Kingdom End"/>\n'), encoding='utf-8')
        said = []
        leave = game.leave_out_for(save, self.root / 'game', said.append)
        self.assertEqual(leave, ('ego_dlc_mini_01', 'ego_dlc_mini_02'))
        self.assertEqual(said, ['without-minis.xml was made without Hyperion Pack, Envoy Pack: this session\'s X4 leave them out'])
        links = []
        view = game.create_view(self.root / 'game', self.root / 'lanes/c1', leave_out=leave,
                                junction=lambda target, link: (links.append(link.name), link.mkdir()))
        self.assertEqual(sorted(name for name in links if name.startswith('ego_dlc_')), ['ego_dlc_boron', 'ego_dlc_split'])
        self.assertEqual(game.dlc_ids(view), ['ego_dlc_boron', 'ego_dlc_split'])
        # the save's own set, more or less of it: nothing left out; a save no X4 save, or no save: nothing either
        same = self.root / 'all.xml'
        same.write_text(save_text(''.join(f'<patch extension="{n}" version="900" name="{n}"/>\n' for n in
                                          ('ego_dlc_split', 'ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02'))), encoding='utf-8')
        self.assertEqual(game.leave_out_for(same, self.root / 'game', said.append), ())
        (self.root / 'fake.xml.gz').write_bytes(b'SAVE-1')
        self.assertEqual(game.leave_out_for(self.root / 'fake.xml.gz', self.root / 'game', said.append), ())
        self.assertEqual(game.leave_out_for(None, self.root / 'game', said.append), ())
        # a save made with a DLC this PC does not run: refused before X4 drops what it brought
        terran = self.root / 'terran.xml'
        terran.write_text(save_text('<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
                                    '<patch extension="ego_dlc_terran" version="900" name="Cradle of Humanity"/>\n'), encoding='utf-8')
        with self.assertRaisesRegex(SystemExit, 'Cradle of Humanity'):
            game.leave_out_for(terran, self.root / 'game', said.append)

    def test_a_dlc_switched_off_here_is_still_the_saves(self):
        """Issue #10 (16 Dec): with X4LS_DLC_OFF=ego_dlc_boron, a save made with Kingdom End lost it from its own set too
        (save_dlcs left NOT_IN_VIEWS out), so a joiner of that save, a late joiner's join save included, went on and
        loaded another world. The save keeps it; this PC does not run it: refused."""
        patch = mock.patch.object(game, 'NOT_IN_VIEWS', frozenset({'ego_dlc_ventures', 'ego_dlc_boron'}))
        patch.start()
        self.addCleanup(patch.stop)
        extensions = self.root / 'game/extensions'
        for name in ('ego_dlc_split', 'ego_dlc_boron'):
            (extensions / name).mkdir(parents=True)
            (extensions / name / 'content.xml').write_text(f'<content id="{name}" version="900">', encoding='utf-8')
        self.assertEqual(game.installed_dlcs(self.root / 'game'), {'ego_dlc_split': '900'})   # what this PC runs
        save = self.root / 'join-save.xml'
        save.write_text(SAVE_HEAD, encoding='utf-8')
        self.assertEqual(game.save_dlcs(save), {'ego_dlc_split': '900', 'ego_dlc_boron': '900'})
        with self.assertRaisesRegex(SystemExit, 'Kingdom End'):
            game.leave_out_for(save, self.root / 'game')                         # a joiner's or late joiner's save
        with self.assertRaisesRegex(SystemExit, 'Kingdom End'):
            game.leave_out_used(game.save_dlcs(save), self.root / 'game', 'the session')   # an early joiner's recipe set
        without = self.root / 'without.xml'   # a save made without it (its host had it off too): the same world, joined
        without.write_text(save_text('<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'), encoding='utf-8')
        self.assertEqual(game.leave_out_for(without, self.root / 'game'), ())

    def test_an_early_joiner_takes_the_sessions_dlcs_from_the_host_recipe(self):
        """Run d7, 5 Dec 2026: an early hot joiner starts X4 before the join save exists (a stand-in file), so its view
        linked every installed DLC; the session's save had no ego_dlc_mini_01/_02 and the joiner's load made their two
        clusters and ten story NPCs. session.join gives leave_out_used the host recipe's 'dlcs' instead."""
        self.only_ventures_left_out()
        extensions = self.root / 'game/extensions'
        for name in ('ego_dlc_split', 'ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02'):
            (extensions / name).mkdir(parents=True)
            (extensions / name / 'content.xml').write_text(f'<content id="{name}" version="900">', encoding='utf-8')
        said = []
        session = {'ego_dlc_split': '900', 'ego_dlc_boron': '900'}
        self.assertEqual(game.leave_out_used(session, self.root / 'game', 'the session', said.append),
                         ('ego_dlc_mini_01', 'ego_dlc_mini_02'))
        self.assertEqual(said, ['the session was made without Hyperion Pack, Envoy Pack: this session\'s X4 leave them out'])
        self.assertEqual(game.leave_out_used(None, self.root / 'game', 'the session', said.append), ())   # an older recipe
        with self.assertRaisesRegex(SystemExit, 'Cradle of Humanity'):
            game.leave_out_used({'ego_dlc_split': '900', 'ego_dlc_terran': '900'}, self.root / 'game', 'the session')
        # the recipe's set is the save's own: build_play_overlay.save_dlcs, None for an early joiner's stand-in
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
        import build_play_overlay
        save = self.root / 'without-minis.xml'
        save.write_text(save_text('<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
                                  '<patch extension="ego_dlc_boron" version="900" name="Kingdom End"/>\n'), encoding='utf-8')
        self.assertEqual(build_play_overlay.save_dlcs(save), session)
        (self.root / 'standin.bin').write_bytes(hotjoin.EARLY_STANDIN)
        self.assertIsNone(build_play_overlay.save_dlcs(self.root / 'standin.bin'))

    def test_mismatch_names_missing_extra_and_other_versions(self):
        used = {'ego_dlc_split': '900', 'ego_dlc_boron': '900', 'ego_dlc_terran': '900'}
        self.assertEqual(game.dlc_mismatch(used, dict(used)), ([], [], []))
        installed = {'ego_dlc_split': '901', 'ego_dlc_boron': '', 'ego_dlc_ventures': '900'}
        self.assertEqual(game.dlc_mismatch(used, installed), (['ego_dlc_terran'], ['ego_dlc_ventures'], ['ego_dlc_split']))
        self.assertEqual(game.dlc_names(['ego_dlc_boron', 'ego_dlc_mini_02', 'ego_dlc_new']),
                         'Kingdom End, Envoy Pack, ego_dlc_new')


if __name__ == '__main__':
    unittest.main()
