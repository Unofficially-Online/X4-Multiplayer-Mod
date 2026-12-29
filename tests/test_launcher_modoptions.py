"""modoptions.py: what a mod's menus keep on the PC is the game's in a session; a guest's own values come back afterwards."""
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))

from lockstep.launcher import extension, modoptions, mods, netplay, profile  # noqa: E402

UI_XML = ('<?xml version="1.0" encoding="utf-8"?>\n<addon name="a_mod">\n  <environment type="menus">\n    <file name="ui/a.lua" />\n'
          '    <savedvariable name="__A_MODS" storage="userdata" />\n    <savedvariable name="a_mod_map" storage="userdata"/>\n'
          '    <savedvariable name="only_now" storage="session" />\n    <savedvariable name="__CORE_CHAT_WINDOW" storage="userdata" />\n'
          '    <savedvariable name="X4LAN_CHAT_SAVED" storage="userdata" />\n    <savedvariable name="no name" storage="userdata" />\n'
          '  </environment>\n</addon>\n')
HEAD = '<?xml version="1.0" encoding="UTF-8"?>\n<uidata version="1">\n  <data environment="menus">\n'
TAIL = '</data>\n</uidata>\n'
CHAT = '__CORE_CHAT_WINDOW = {\n[&quot;y&quot;]=360.000000,\n[&quot;announcements&quot;]={},}\n\n'


def value(speed, name='__A_MODS'):
    return f'{name} = {{\n[&quot;speed&quot;]={speed}.000000,}}\n\n'


class Files(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.mod = self.root / 'mods' / 'a_mod'
        self.mod.mkdir(parents=True)
        (self.mod / 'content.xml').write_text('<content id="a_mod" version="100" />')
        (self.mod / 'ui.xml').write_text(UI_XML)
        self.environ = mock.patch.dict(os.environ)
        self.environ.start()
        self.addCleanup(self.environ.stop)
        os.environ.pop(mods.ENV, None)
        os.environ.pop(mods.BORROWED_ENV, None)
        modoptions.ran_borrowed = None

    def entry(self, folder=None):
        folder = folder or self.mod
        return {'folder': folder.name, 'path': str(folder), 'id': folder.name, 'name': 'A', 'version': '100', 'sha256': '0' * 64,
                'workshop': ''}


class Names(Files):
    def test_the_names_come_from_the_mods_own_ui_xml(self):
        self.assertEqual(modoptions.declared(self.mod), ['__A_MODS', 'a_mod_map'])   # not X4's, not ours, no odd name
        self.assertEqual(modoptions.config_line(), '')                              # no active mod
        mods.activate([self.entry()])
        self.assertEqual(modoptions.config_line(), "X4LAN_CONFIG.native_gate_mod_saved = {'__A_MODS', 'a_mod_map'}\n")

    def test_a_mod_with_lua_that_keeps_nothing_is_told_too(self):
        (self.mod / 'ui.xml').write_text('<addon name="a_mod"><environment type="menus"><file name="ui/a.lua"/></environment></addon>')
        mods.activate([self.entry()])
        self.assertEqual(modoptions.config_line(), 'X4LAN_CONFIG.native_gate_mod_saved = {}\n')
        (self.mod / 'ui.xml').write_text('<addon><savedvariable')   # nobody here can read it, X4 perhaps
        self.assertEqual(modoptions.config_line(), 'X4LAN_CONFIG.native_gate_mod_saved = {}\n')
        (self.mod / 'ui.xml').unlink()                              # scripts or ships alone
        self.assertEqual(modoptions.config_line(), '')

    def test_a_mod_packed_in_catalogs(self):
        packed = self.root / 'mods' / 'packed'
        packed.mkdir()
        files = [('md/x.xml', b'<mdscript/>'), ('ui.xml', UI_XML.encode())]
        (packed / 'ext_01.cat').write_text(''.join(f'{n} {len(b)} 0 {"0" * 32}\n' for n, b in files))
        (packed / 'ext_01.dat').write_bytes(b''.join(b for _, b in files))
        self.assertEqual(modoptions.declared(packed), ['__A_MODS', 'a_mod_map'])

    def test_a_mod_without_menus_or_with_a_broken_file_names_nothing(self):
        (self.mod / 'ui.xml').write_text('<addon><savedvariable')
        self.assertEqual(modoptions.declared(self.mod), [])
        (self.mod / 'ui.xml').unlink()
        (self.mod / 'ext_01.cat').write_text('no catalog\n')
        (self.mod / 'ext_01.dat').write_bytes(b'')
        self.assertEqual(modoptions.declared(self.mod), [])
        self.assertEqual(modoptions.declared(self.root / 'nowhere'), [])

    def test_never_more_names_than_the_gate_takes(self):
        (self.mod / 'ui.xml').write_text('<addon>' + ''.join(f'<savedvariable name="v{n:02}" storage="userdata"/>' for n in range(40)) + '</addon>')
        mods.activate([self.entry()])
        self.assertEqual(modoptions.saved_names(), [f'v{n:02}' for n in range(32)])
        core = Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_mod_options_core.lua'
        if core.is_file():   # the gate's half
            self.assertIn(f'K.NAMES_MAX={modoptions.NAMES_MAX} ', core.read_text(encoding='utf-8'))

    def test_only_a_joined_game_or_a_continued_save_borrows(self):
        mods.activate([self.entry()], borrowed=True)
        self.assertTrue(mods.borrowed())
        mods.activate([self.entry()])
        self.assertFalse(mods.borrowed())
        mods.activate([self.entry()], borrowed=True)
        mods.activate([])
        self.assertFalse(mods.borrowed())


class X4sFile(unittest.TestCase):
    def test_only_the_named_variable_changes(self):
        data = (HEAD + CHAT + value(1) + 'flag = false\n' + value(3, 'other') + TAIL).encode()
        self.assertEqual(list(modoptions.variables(data)), ['__CORE_CHAT_WINDOW', '__A_MODS', 'flag', 'other'])
        self.assertEqual(modoptions.variables(data)['__A_MODS'], value(1).encode())
        made = modoptions.with_values(data, {'__A_MODS': value(2).encode()})
        self.assertEqual(made, (HEAD + CHAT + 'flag = false\n' + value(3, 'other') + value(2) + TAIL).encode())
        self.assertEqual(modoptions.with_values(data, {'nobody': None}), data)

    def test_a_text_that_looks_like_a_variable_is_a_text(self):
        text = '__A_MODS = {\n[&quot;note&quot;]=&quot;a \\&quot;quote\\\\&quot;,\n[&quot;long&quot;]=&quot;one\\\n__CORE_CHAT_WINDOW = 5\\\nend&quot;,}\n\n'
        data = (HEAD + text + CHAT + TAIL).encode()
        found = modoptions.variables(data)
        self.assertEqual(list(found), ['__A_MODS', '__CORE_CHAT_WINDOW'])
        self.assertEqual(found['__A_MODS'], text.encode())

    def test_a_file_of_another_shape_is_left_alone(self):
        self.assertEqual(modoptions.variables(b'<uidata><seen id="help"/></uidata>'), {})
        self.assertIsNone(modoptions.with_values(b'<uidata><seen id="help"/></uidata>', {'a': b'a = 1\n'}))


class OwnProfile(Files):
    def setUp(self):
        super().setUp()
        self.own = self.root / 'own'
        self.own.mkdir()
        (self.own / 'config.xml').write_text('<config></config>')
        (self.own / 'uidata.xml').write_text(HEAD + value(5) + CHAT + TAIL, newline='\n')
        self.docs = self.root / 'docs'

    def prepare(self):
        return profile.prepare(profile.PROFILES[0], ['x'], root=self.docs, own=self.own)


class Profiles(OwnProfile):
    def speed(self, path):
        text = modoptions.variables((path / 'uidata.xml').read_bytes()).get('__A_MODS')
        return None if text is None else int(text.split(b']=')[1].split(b'.')[0])

    def x4_leaves(self, path, speed):
        data = (path / 'uidata.xml').read_bytes()
        (path / 'uidata.xml').write_bytes(modoptions.with_values(data, {'__A_MODS': value(speed).encode()}))

    def test_what_the_host_set_does_not_stay_with_the_guest(self):
        mods.activate([self.entry()])
        path = self.prepare()
        self.assertEqual(self.speed(path), 5)            # the player's own single-player options, once
        self.x4_leaves(path, 7)                          # changed in a game they hosted: theirs
        path = self.prepare()
        self.assertEqual(self.speed(path), 7)
        self.assertIn('1 of 2', profile.last_note)
        mods.activate([self.entry()], borrowed=True)        # joins with the X4 that runs, no new start
        modoptions.plays_borrowed(path)
        self.x4_leaves(path, 1)                          # the host's set, kept by X4
        path = self.prepare()                            # a Resync: X4 starts again as a guest
        self.assertEqual(self.speed(path), 7)
        self.x4_leaves(path, 1)
        mods.activate([self.entry()])                    # their own game again
        path = self.prepare()
        self.assertEqual(self.speed(path), 7)
        self.assertEqual(self.speed_of_own(), 5)         # the own profile is only read

    def speed_of_own(self):
        return self.speed(self.own)

    def test_a_menus_own_table_stays_the_players_in_a_joined_game(self):
        def leaves(path, shared):
            (path / 'uidata.xml').write_text(HEAD + CHAT + value(1) + value(9, 'a_mod_map') + shared + TAIL, newline='\n')

        def map_speed(path):
            text = modoptions.variables((path / 'uidata.xml').read_bytes()).get('a_mod_map')
            return None if text is None else int(text.split(b']=')[1].split(b'.')[0])
        mods.activate([self.entry()], borrowed=True)
        path = self.prepare()
        leaves(path, 'X4LAN_MOD_SHARED = {\n[1.000000]=&quot;__A_MODS&quot;,}\n\n')   # the gate: this one is the game's
        path = self.prepare()
        self.assertEqual((self.speed(path), map_speed(path)), (5, 9))
        self.assertNotIn('X4LAN_MOD_SHARED', modoptions.variables((path / 'uidata.xml').read_bytes()))   # said anew by each session
        leaves(path, '')                                  # nothing said (the gate's part was off, X4 ended early): none is taken
        (path / 'uidata.xml').write_bytes((path / 'uidata.xml').read_bytes().replace(b'9.0', b'4.0'))
        path = self.prepare()
        self.assertEqual((self.speed(path), map_speed(path)), (5, 9))

    def test_a_guest_without_own_options_does_not_inherit_the_hosts(self):
        (self.own / 'uidata.xml').unlink()
        mods.activate([self.entry()], borrowed=True)
        path = self.prepare()
        (path / 'uidata.xml').write_text(HEAD + CHAT + value(1) + TAIL, newline='\n')
        path = self.prepare()
        self.assertIsNone(self.speed(path))
        self.assertIn('__CORE_CHAT_WINDOW', modoptions.variables((path / 'uidata.xml').read_bytes()))   # X4's own stays

    def test_a_mod_used_for_the_first_time_brings_the_own_options_into_an_old_profile(self):
        path = self.prepare()                            # no mods: the file came over as a whole
        (path / 'uidata.xml').write_text(HEAD + CHAT + TAIL, newline='\n')   # X4 ran without the mod and forgot it
        mods.activate([self.entry()])
        self.assertEqual(self.speed(self.prepare()), 5)

    def test_options_outlive_games_without_the_mod(self):
        mods.activate([self.entry()])
        self.x4_leaves(self.prepare(), 8)
        mods.activate([])
        path = self.prepare()
        (path / 'uidata.xml').write_text(HEAD + CHAT + TAIL, newline='\n')
        self.prepare()
        mods.activate([self.entry()])
        self.assertEqual(self.speed(self.prepare()), 8)

    def test_without_such_mods_nothing_is_written(self):
        path = self.prepare()
        self.assertEqual((path / 'uidata.xml').read_bytes(), (self.own / 'uidata.xml').read_bytes())
        self.assertFalse((path / modoptions.STATE).exists())
        modoptions.plays_borrowed(path)
        self.assertFalse((path / modoptions.STATE).exists())

    def test_a_file_of_another_shape_stays_and_is_said(self):
        mods.activate([self.entry()])
        path = self.prepare()
        (path / 'uidata.xml').write_bytes(b'<uidata><seen/></uidata>')
        path = self.prepare()
        self.assertEqual((path / 'uidata.xml').read_bytes(), b'<uidata><seen/></uidata>')
        self.assertIn('another shape', profile.last_note)

    def test_a_broken_note_of_the_launcher_counts_as_none(self):
        mods.activate([self.entry()])
        path = self.prepare()
        for text in ('{', '[]', json.dumps({'names': ['__A_MODS'], 'borrowed': True, 'own': {'__A_MODS': 'os.exit()'}})):
            (path / modoptions.STATE).write_text(text)
            self.assertEqual(modoptions.read_state(path)['own'], {})

    def test_who_joined_and_then_hosts_needs_a_new_x4(self):
        mods.activate([self.entry()], borrowed=True)
        path = self.prepare()
        self.assertIsNone(modoptions.start_again_why(path))
        modoptions.plays_borrowed(path)
        mods.activate([self.entry()])
        self.assertIn('mod options', modoptions.start_again_why(path))
        self.prepare()
        self.assertIsNone(modoptions.start_again_why(path))


class LateGuest(OwnProfile):
    """The gate's options core (test_native_gate_mod_options, LuaJIT) and this launcher together: the owner's rule of 25 Dec,
    a player's own single-player options are never written over. X4's part, writing its Lua tables down when it ends, is by hand."""
    OWN = '{mod={speed=9,name="mine"},own={z=1}}'

    def setUp(self):
        super().setUp()
        (self.mod / 'ui.xml').write_text(UI_XML.replace('__A_MODS', 'MOD_SAVED'))
        (self.own / 'uidata.xml').write_text(HEAD + self.x4_writes('MOD_SAVED', {'mod': {'speed': 9, 'name': 'mine'}, 'own': {'z': 1}}) + CHAT + TAIL,
                                             newline='\n')

    def x4_writes(self, name, table):
        def text(v):
            if isinstance(v, dict):
                return '{' + ''.join(f'\n[&quot;{k}&quot;]={text(v[k])},' for k in sorted(v)) + '}'
            return str(v).lower() if isinstance(v, bool) else f'&quot;{v}&quot;' if isinstance(v, str) else f'{v:.6f}'
        return f'{name} = {text(table)}\n\n'

    def x4_ends(self, path, lua):
        """X4 writes the menus' saved tables into the profile it ran with."""
        def plain(v):
            return {k: plain(x) for k, x in v.items()} if hasattr(v, 'items') else v
        data = (path / 'uidata.xml').read_bytes()
        put = {name: self.x4_writes(name, plain(lua.eval(f'env.{name}'))).encode() for name in ('MOD_SAVED', 'X4LAN_MOD_SHARED')}
        (path / 'uidata.xml').write_bytes(modoptions.with_values(data, put))

    def test_a_late_guests_own_options_are_never_written_over(self):
        import test_native_gate_mod_options as play
        single = (self.own / 'uidata.xml').read_bytes()
        mine = modoptions.variables(single)['MOD_SAVED']
        for early in (False, True):                       # True: X4 ends before the guest's first step in the game
            with self.subTest(early=early):
                mods.activate([self.entry()], borrowed=True)
                path = self.prepare()
                self.assertEqual(modoptions.variables((path / 'uidata.xml').read_bytes())['MOD_SAVED'], mine)
                game = play.Game([play.A, play.B, '{}'])
                del game.pcs[3]
                game.run(300)
                state = game.pcs[1].eval('S.mod_options.join_state()')
                guest = game.pc(3, 3, self.OWN, "{[1]={['$MOD_SAVED']=" + play.A + '}}')
                for due, events in game.log.items():
                    guest.globals().DUE[due] = events
                guest.execute(f"S.tick={game.tick};S.mod_options.join_restore('{state}')")
                if early:                                 # the mod itself read the game's table at once
                    guest.execute("env.MOD_SAVED=env.GetNPCBlackboard(tonumber(1001)+0ULL,'$MOD_SAVED')")
                else:
                    game.pcs[3] = guest
                    game.run(40)
                    guest.execute('menu(function(t) t.mod.speed=8 end)')
                    game.run(40)
                    self.assertIn('speed=8', game.saved(1))
                self.assertNotIn('own=', guest.eval('show(env.MOD_SAVED)') if early else '')
                self.assertNotIn('speed=9', guest.eval('show(env.MOD_SAVED)'))   # in the game: the game's
                self.x4_ends(path, guest)
                self.assertNotEqual(modoptions.variables((path / 'uidata.xml').read_bytes())['MOD_SAVED'], mine)
                path = self.prepare()                     # a Resync, or the next game of somebody else
                self.assertEqual(modoptions.variables((path / 'uidata.xml').read_bytes())['MOD_SAVED'], mine)
                mods.activate([self.entry()])             # and in a game of their own
                path = self.prepare()
                self.assertEqual(modoptions.variables((path / 'uidata.xml').read_bytes())['MOD_SAVED'], mine)
                self.assertEqual((self.own / 'uidata.xml').read_bytes(), single)   # single player's file: only read, to the byte


class ContinuedSave(Files):
    def test_both_ways_a_saves_mods_are_known_make_its_options_the_saves(self):
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.log = lambda text: None
        flow.x4_install = lambda: self.root
        flow.refresh_host_starts = lambda: None
        flow.backend = None   # no launcher behind it: which DLC packs are installed is not known here
        entry = self.entry()
        cache = SimpleNamespace(save=lambda: None)
        with mock.patch.multiple(mods, installed=lambda *a: {'a_mod': entry}, default_cache=lambda: cache, workshop_stubs=lambda i: {},
                                 with_hash=lambda e, c=None: e, compare=lambda *a, **k: ([], [entry])):
            flow.activate_saved_mods({'mods': [entry]})          # the game's own record
            self.assertTrue(mods.borrowed())
            mods.activate([entry])
            self.assertFalse(mods.borrowed())
            with mock.patch.object(netplay, 'game_save_head', lambda save: '<patches><patch extension="a_mod" version="100"/></patches>'):
                flow.activate_saved_mods({'save': 'x'})          # an older save: its header names them
            self.assertTrue(mods.borrowed())


class Config(Files):
    def test_the_line_stands_in_every_clients_config(self):
        overlay = self.root / 'overlay' / 'ui'
        overlay.mkdir(parents=True)
        (overlay / 'config.lua.append').write_text('')
        with mock.patch.object(extension, 'PLACEHOLDERS', ()):
            self.assertNotIn('native_gate_mod_saved', extension.config_text(overlay.parent, 1, 0, '0' * 32, 2))
            mods.activate([self.entry()])
            self.assertIn("native_gate_mod_saved = {'__A_MODS', 'a_mod_map'}", extension.config_text(overlay.parent, 1, 0, '0' * 32, 2))


if __name__ == '__main__':
    unittest.main()
