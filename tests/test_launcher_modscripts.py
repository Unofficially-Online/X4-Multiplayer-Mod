"""The background scripts of a game's mods as the launcher names them to the gate (src/lockstep/launcher/modscripts.py)."""
import re
import unittest
from pathlib import Path
from unittest import mock

import test_launcher_modoptions as shared
from lockstep.launcher import extension, mods, modscripts, session

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = '<?xml version="1.0" encoding="utf-8"?>\n<!-- <mdscript name="NotThis"> -->\n<mdscript name="{}"><cues/></mdscript>\n'


def locked(folder, file='md/a.xml'):
    """modscripts.heads for a PC where another program holds FILE of the mod in FOLDER, or it has no right to read it."""
    real = modscripts.heads

    def heads(of, most=modscripts.HEAD_BYTES):
        if Path(of) == Path(folder):
            raise PermissionError(13, 'Permission denied', str(Path(folder) / file))
        return real(of, most)
    return mock.patch.multiple(modscripts, heads=heads, WAIT_S=0)


class Scripts(shared.Files):
    def script(self, file, name, folder=None):
        md = (folder or self.mod) / 'md'
        md.mkdir(exist_ok=True)
        (md / file).write_text(SCRIPT.format(name))

    def test_the_names_come_from_the_mods_own_scripts(self):
        self.script('b.xml', 'A_Mod_Second')
        self.script('A.XML', 'A_Mod_First')
        self.assertEqual(modscripts.config_line(), '')   # no active mod
        mods.activate([self.entry()])
        self.assertEqual(modscripts.config_line(), "X4LAN_CONFIG.native_gate_mod_scripts = {'A_Mod_First', 'A_Mod_Second'}\n")

    def test_what_is_no_script_of_the_mods_own_names_nothing(self):
        md = self.mod / 'md'
        (md / 'deeper').mkdir(parents=True)
        (md / 'patch.xml').write_text('<diff><add sel="/mdscript"/></diff>')     # changes one of X4's
        (md / 'odd.xml').write_text('<mdscript name="a\'] = 1"/>')
        (md / 'none.xml').write_text('<mdscript/>')
        (md / 'broken.xml').write_text('no xml')
        (md / 'readme.txt').write_text(SCRIPT.format('Text'))
        (md / 'deeper' / 'x.xml').write_text(SCRIPT.format('Deeper'))
        (self.mod / 'aiscripts').mkdir()
        (self.mod / 'aiscripts' / 'x.xml').write_text('<aiscript name="A_Ships"/>')
        mods.activate([self.entry()])
        self.assertEqual(modscripts.names(), [])
        self.assertEqual(modscripts.config_line(), '')

    def test_a_mod_this_pc_cannot_read_is_marked_and_gives_no_scripts(self):
        self.script('a.xml', 'A_Mod')
        plain = mods.activate([self.entry()])
        self.assertEqual(set(plain[0]), set(mods.RECORD_KEYS))          # nothing new in a list without such a mod
        self.assertEqual(mods.unread_line(), '')
        with locked(self.mod):
            record = mods.activate([self.entry()])
            self.assertEqual(record, [dict(plain[0], unread='md/a.xml')])   # the file, no PC's own words or paths
            self.assertEqual(modscripts.scripts(), [])                  # the start goes on
            self.assertIn('md/a.xml: Permission denied', mods.unread_line())
        self.assertEqual(modscripts.scripts(), [])                      # and stays so for this game, readable again or not
        self.assertEqual(mods.valid_record(record), record)
        self.assertEqual(mods.activate([self.entry()]), plain)          # the next game reads it again

    def test_the_names_pass_over_a_marked_mod_and_no_other(self):
        self.script('a.xml', 'A_Mod')
        mods.activate([self.entry()])
        with locked(self.mod):
            for ask in (modscripts.names, modscripts.config_line):      # readable at the join: the others' lists have it
                self.assertRaisesRegex(SystemExit, 'can no longer read the scripts of the mod', ask)
            mods.activate([self.entry()])
            self.assertEqual(modscripts.config_line(), '')
        self.assertEqual(modscripts.config_line(), '')                  # one list for the whole game

    def test_a_mod_that_cannot_be_read_any_more_ends_the_start(self):
        self.script('a.xml', 'A_Mod')
        mods.activate([self.entry()])
        with locked(self.mod), self.assertRaisesRegex(SystemExit, r'can no longer read the scripts of the mod .*md/a\.xml: Permission denied'):
            modscripts.scripts()

    def test_a_file_held_for_a_moment_is_read_the_next_time(self):
        self.script('a.xml', 'A_Mod')
        real, asked = modscripts.heads, []

        def heads(folder, most):
            asked.append(1)
            if len(asked) < modscripts.TRIES:
                raise PermissionError(13, 'in use')
            return real(folder, most)
        with mock.patch.multiple(modscripts, heads=heads, WAIT_S=0):
            self.assertNotIn('unread', mods.activate([self.entry()])[0])

    def test_a_folder_without_rights_is_not_an_empty_one(self):
        self.script('a.xml', 'A_Mod')
        real = modscripts.os.listdir
        for closed, says in ((self.mod, 'its folder'), (self.mod / 'md', 'md')):
            def listdir(folder, closed=closed):
                if Path(folder) == closed:
                    raise PermissionError(13, 'Permission denied', str(folder))
                return real(folder)
            with self.subTest(says), mock.patch.object(modscripts.os, 'listdir', listdir), mock.patch.object(modscripts, 'WAIT_S', 0):
                self.assertEqual(mods.activate([self.entry()])[0].get('unread'), says)

    def test_a_catalog_that_is_none_or_has_no_data_is_the_same_on_every_pc(self):
        self.script('a.xml', 'A_Mod')
        (self.mod / 'ext_01.cat').write_text('md/b.xml 5 0 ' + '0' * 32 + '\n')   # no ext_01.dat
        self.assertNotIn('unread', mods.activate([self.entry()])[0])
        self.assertEqual([sorted(files) for files in modscripts.scripts()], [['md/a.xml']])
        (self.mod / 'ext_02.cat').write_text('no catalog\n')
        (self.mod / 'ext_02.dat').write_bytes(b'')
        self.assertNotIn('unread', mods.activate([self.entry()])[0])
        self.assertEqual(modscripts.scripts(), [{}])

    def test_a_script_that_breaks_off_later_still_has_its_name(self):
        (self.mod / 'md').mkdir()
        (self.mod / 'md' / 'long.xml').write_text(SCRIPT.format('Long')[:-12] + '<x/>' * modscripts.HEAD_BYTES)
        mods.activate([self.entry()])
        self.assertEqual(modscripts.names(), ['Long'])

    def test_a_mod_packed_in_catalogs(self):
        def pack(name, files):
            (self.mod / f'{name}.cat').write_text(''.join(f'{n} {len(b)} 0 {"0" * 32}\n' for n, b in files))
            (self.mod / f'{name}.dat').write_bytes(b''.join(b for _, b in files))
        text = lambda name: SCRIPT.format(name).encode()
        pack('ext_01', [('ui.xml', b'<addon/>'), ('md/one.xml', text('Old')), ('md/two.xml', text('Two'))])
        pack('ext_02', [('md/One.xml', text('New'))])                    # the later catalog's
        pack('subst_01', [('md/notifications.xml', text('Notifications'))])   # stands in X4's place
        self.script('two.xml', 'Loose')                                  # the loose file's
        mods.activate([self.entry()])
        self.assertEqual(modscripts.names(), ['Loose', 'New'])
        (self.mod / 'ext_03.cat').write_text('no catalog\n')
        (self.mod / 'ext_03.dat').write_bytes(b'')
        self.assertEqual(modscripts.names(), [])

    def test_never_more_names_than_the_gate_takes(self):
        with mock.patch.object(modscripts, 'heads', return_value={str(n): SCRIPT.format(f'S{n:04}').encode() for n in range(2100)}):
            mods.activate([self.entry()])
            self.assertEqual(modscripts.names(), [f'S{n:04}' for n in range(2048)])
        types = ROOT / 'src/native/engine/players/missions/mission_owners/types.h'
        if types.is_file():   # the gate's half
            self.assertEqual(re.search(r'#define MPP_MODS (\d+)u', types.read_text(encoding='utf-8')).group(1), str(modscripts.NAMES_MAX))

    def test_the_line_stands_in_every_clients_config(self):
        overlay = self.root / 'overlay' / 'ui'
        overlay.mkdir(parents=True)
        (overlay / 'config.lua.append').write_text('')
        self.script('a.xml', 'A_Mod')
        line = "X4LAN_CONFIG.native_gate_mod_scripts = {'A_Mod'}\n"
        with mock.patch.object(extension, 'PLACEHOLDERS', ()):
            self.assertNotIn('native_gate_mod_scripts', extension.config_text(overlay.parent, 1, 0, '0' * 32, 2))
            mods.activate([self.entry()])
            self.assertIn(line, extension.config_text(overlay.parent, 1, 0, '0' * 32, 2))
        self.assertIn(line, session.remote_config('127.0.0.1', 1, '0' * 32, 2, 2, 60)['config'])


if __name__ == '__main__':
    unittest.main()
