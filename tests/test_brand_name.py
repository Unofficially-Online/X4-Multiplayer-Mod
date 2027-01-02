"""The mod is called Silver's Multiplayer Mod wherever a player reads, and the name stands in one place of the code (the owner,
1 Jan 2027; src/lockstep/launcher/modname.py, tools/dev/brand.py). With it must not change: the install folder, the registry
keys, the codes by which Windows knows the product. What an older version left under the old name is found and replaced, never
doubled. Synthetic: no X4, no Steam, nothing installed; the installer's rows go to a recorder in msilib's place."""
import ast
import gzip
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tools' / 'dev')]
import brand  # noqa: E402
from lockstep.launcher import (discord_rpc, dlcs, extension, linuxplat, modname, netkit, netlobby, netplay, profile,  # noqa: E402
                               progress, progresswin, shop, steamlib, steamplay, steamwhy, updatecheck)
from lockstep.master import page  # noqa: E402

NAME, OLD = modname.MOD_NAME, modname.OLD_NAMES[0]
LAUNCHER = ROOT / 'src' / 'lockstep' / 'launcher'


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


msi = load('make_playtest_msi')


def shell():
    """sh (Git's on Windows, never WSL's), None without one."""
    if os.name != 'nt':
        return shutil.which('bash') or shutil.which('sh')
    git = Path(r'C:\Program Files\Git\bin\bash.exe')
    return str(git) if git.is_file() else None


class EveryText(unittest.TestCase):
    def test_no_text_a_player_reads_has_the_old_name(self):
        """A text written with the old name on another line comes in with a merge: python tools/dev/brand.py --apply mends it."""
        self.assertEqual([f'{p.file}:{p.line}: {p.kind}: {p.text[:150]}' for p in brand.check()], [])

    def test_the_name_is_the_owners(self):
        self.assertEqual(NAME, "Silver's Multiplayer Mod")
        self.assertTrue(NAME.isascii())                                     # a plain apostrophe
        self.assertEqual(progresswin.MOD_NAME, NAME)                         # its own copy: it runs without the package
        self.assertEqual((msi.RELEASE_NAME, msi.RELEASE_OLD_NAMES), (NAME, modname.OLD_NAMES))

    def test_the_longer_name_cuts_off_no_line(self):
        """A line of the Multiplayer page ends after so many letters, and the name has 15 more than the old one."""
        lacks = [line for again in ('join', 'continue') for line in dlcs.lacks_lines(('ego_dlc_mini_01', 'ego_dlc_mini_02'), again=again)]
        for text in (netkit.second_x4_text('a new game for 1 player and 7 drop-in slots'), steamplay.SKIP_TIP, netlobby.MODS_NOTICE, *lacks):
            for read in (text, shop.words(text, shop.GOG)):
                self.assertLessEqual(len(read), netplay.LINE_MAX_CHARS, read)

    def test_what_reads_badly_is_named(self):
        for text in (f'start the {NAME}', "start a {MOD_NAME}", f"{NAME}'s log", "{MOD_NAME}'s log", 'mods other\n  than the mod'):
            self.assertRegex(text, brand.AWKWARD)
        for text in (f'start {NAME}', "the mod's log", 'other mods than this one'):
            self.assertNotRegex(text, brand.AWKWARD)

    def test_every_place_that_keeps_the_old_name_says_why(self):
        for files, pattern, why in brand.KEEP:
            re.compile(pattern)
            self.assertGreater(len(why), 20, (files, pattern))

    def found(self, source, kind='package', name='src/lockstep/launcher/new.py'):
        return [(p.kind, bool(p.why)) for p in brand.places(name, source, kind)]

    def test_what_counts_as_a_text(self):
        for source, wanted in ((f"say('{OLD} is here')", [('text', False)]),
                               (f'say(f"{{x}}: {OLD}")', [('text', False)]),
                               (f"self.log(f'steam: {OLD} {{x}}')", [('text', True)]),           # a row of our logs
                               (f"KEY = 'Software\\\\{OLD}\\\\Kits'", [('text', True)]),           # the registry, the folder
                               (f"kit = base / '{OLD}'", [('text', True)]),
                               (f"note(f'(before: \"{OLD}\")')", [('text', True)]),
                               (f'def f():\n    """What {OLD} does."""\n', [('doc', False)]),
                               (f'x = 1   # {OLD}', [('comment', False)]),
                               ("say('X4 '\n    'Online is here')", [('text', False)])):          # in two pieces
            with self.subTest(source):
                self.assertEqual(self.found(source), wanted)
        self.assertEqual(self.found(f"DebugError('{OLD}'); f.text = '{OLD}'", 'lua', 'tools/dev/native_gate_x.lua'),
                         [('text', True), ('text', False)])
        self.assertEqual(self.found(f'echo "{OLD}"', 'by hand', 'tools/linux/x'), [('text', False)])

    def test_the_mended_text_reads_well_and_its_quotes_hold(self):
        def mended(source, kind='package'):
            new, hands = brand.rewritten('src/lockstep/launcher/new.py', source, kind)
            self.assertEqual(hands, [])
            self.assertEqual(brand.rewritten('src/lockstep/launcher/new.py', new, kind)[0], new)     # again: nothing more to do
            return new
        for source, wanted in (
                (f"a = '{OLD} is here. {OLD} is good.'", "a = f'{MOD_NAME} is here. The mod is good.'"),
                (f"a = '{OLD}\\'s log'", 'a = "The mod\'s log"'),
                (f"a = 'the folder {{game}}: {OLD} needs it'", "a = f'the folder {{game}}: {MOD_NAME} needs it'"),
                (f"a = f'{{x}} and {OLD}'", "a = f'{x} and {MOD_NAME}'"),
                (f"a = 'Click the {OLD} icon again'", "a = f'Click the \"{MOD_NAME}\" icon again'"),
                (f"a = ('the {OLD} '\n     'server is there')", "a = ('the lobby server'\n     ' is there')"),
                (f"a = 'newer than this {OLD}'", "a = f'newer than this version of {MOD_NAME}'"),
                (f"log('{OLD} starts')", f"log('{OLD} starts')")):
            with self.subTest(source):
                new = mended(source)
                self.assertEqual(new, wanted)
                ast.parse(new)
        for source, wanted in ((f"a = '{OLD} is here'", f'a = "{NAME} is here"'),                     # outside the package: in words
                               (f"a = 'say \"{OLD}\"'", "a = 'say \"Silver\\'s Multiplayer Mod\"'"),
                               (f"a = b'{OLD}: x'", f'a = b"{NAME}: x"'),
                               ("a = ('<title>X4 Multiplayer lobby</title>'\n     '<h1>X4 Multiplayer: public games</h1>')",   # a web page
                                f'a = ("<title>{NAME}: lobby</title>"\n     "<h1>{NAME}: public games</h1>")'),
                               (f'lua = "x = \'{OLD} 0.1\'"', f'lua = "x = \\"{NAME} 0.1\\""')):      # a text in the text
            with self.subTest(source):
                self.assertEqual(mended(source, 'python'), wanted)
                ast.parse(wanted)
        self.assertEqual(mended(f"t = f('{OLD} is ' .. n .. ' and {OLD} goes')", 'page'),
                         "t = f(UI.NAME .. ' is ' .. n .. ' and the mod goes')")
        self.assertEqual(mended(f"t = UI.NAME .. ' is here. {OLD} is good.'", 'page'), "t = UI.NAME .. ' is here. The mod is good.'")
        self.assertEqual(mended(f'{{"lines": ["the {OLD} icon", "D:\\\\{OLD}\\\\saves"]}}', 'json'),
                         f'{{"lines": ["the \\"{NAME}\\" icon", "D:\\\\{OLD}\\\\saves"]}}')
        self.assertEqual(mended(f'# {OLD}\n\n{OLD} runs an {OLD}\ninstall in `C:\\{OLD}`.\n\n'
                                f'## Next\n\nStart **{OLD}**: {OLD} opens.\n', 'markdown'),
                         f'# {NAME}\n\nThe mod runs an install of the mod\nin `C:\\{OLD}`.\n\n'
                         f'## Next\n\nStart **{NAME}**: the mod opens.\n')

        self.assertEqual(mended(f'# Terms of {OLD}\n\nBy using {OLD} (`Unofficially-Online/It`) you agree: {OLD} is free.\n', 'markdown'),
                         f'# Terms of {NAME}\n\nBy using {NAME} (`Unofficially-Online/It`) you agree: the mod is free.\n')

    def test_what_a_person_has_to_decide_is_named_and_not_written(self):
        """A launcher that looks into another folder finds no save and no setting, and a sentence on the old name needs it."""
        for source, kind in ((f"a = os.path.join(local, '{OLD}')", 'package'), (f"a = Path(local, '{OLD}')", 'package'),
                             (f'a = Path(local) / "{OLD}"', 'package'), (f"a = local.joinpath('{OLD}')", 'package'),
                             (f"a = folder.name == '{OLD}'", 'package'), (f"a = ('{OLD}',)", 'package'), (f"a = b'{OLD}'", 'python'),
                             (f"a = folder .. '{OLD}'", 'page'),
                             (f'a = "From now on {OLD} has the name {NAME}."', 'package'),
                             (f"a = f'{{MOD_NAME}} had the name {OLD}.'", 'package'), (f"a = UI.NAME .. ' had the name {OLD}.'", 'page'),
                             (f'{NAME} is here.\n\n| {NAME} | {OLD} |\n', 'markdown')):
            with self.subTest(source):
                new, hands = brand.rewritten('src/lockstep/launcher/new.py', source, kind)
                self.assertEqual((new, len(hands)), (source, 1))
                self.assertEqual(hands[0][0], 1 + source[:source.index(OLD)].count('\n'))             # with its line
        self.assertEqual(brand.rewritten('docs/new.md', f'# X\n\n{NAME} was {OLD}. {OLD} goes.\n', 'markdown')[0],
                         f'# X\n\n{NAME} was {OLD}. The mod goes.\n')                                  # the sentence alone stays
        self.assertEqual(dict(brand.READ)['docs/release-notes/*.md'], 'by hand')

    def test_a_sentence_on_the_old_name_stays_as_it_is(self):
        for text in (f'Your Desktop gets `{NAME}.command`;\none that an earlier version called `{OLD}.command` goes.\n',  # the Mac guide
                     f'# {NAME} (formerly {OLD})\n', f'{OLD} is now {NAME}.\n', f'{OLD} is now called **{NAME}**.\n',
                     f'{NAME} (until now called "{OLD}") is here.\n'):
            self.assertEqual(brand.rewritten('docs/new.md', text, 'markdown'), (text, []))
            self.assertEqual([bool(p.why) for p in brand.places('docs/new.md', text, 'markdown')], [True], text)
        self.assertIn(f'an earlier version called `{OLD}.command` goes', (ROOT / 'docs/MAC-CROSSOVER.md').read_text(encoding='utf-8'))

    def test_in_the_guide_on_other_mods_ours_is_never_just_the_mod(self):
        text = (f"Not {OLD}'s own. {OLD} has a list: it comes with {OLD}.\n\n- {OLD}'s icon and the {OLD} helper: the mod's name\n"
                f'- The {OLD} menu, the {OLD} server\n')
        self.assertEqual(brand.rewritten('docs/MODS.md', text, 'markdown'), (
            f"Not our own. {NAME} has a list: it comes with {NAME}.\n\n- Our icon and our helper: the mod's name\n"
            '- Our menu, the lobby server\n', []))
        self.assertEqual(list(brand.OURS), ['docs/MODS.md'])

    def test_a_module_gets_the_name_from_the_one_place(self):
        head, rest = 'import os\n\nfrom . import a\nfrom .b import (c,\n                d)\n', "\nX = f'{MOD_NAME}'\n"
        self.assertEqual(brand.with_import(head + rest), head + 'from .modname import MOD_NAME\n' + rest)
        self.assertIn('from .modname import MOD_NAME, NAMES\n', brand.with_import("from .modname import NAMES\nX = f'{MOD_NAME}'\n"))
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(brand, 'ROOT', Path(tmp)):   # a merge can lose that line
            module = Path(tmp, 'src/lockstep/launcher/new.py')
            module.parent.mkdir(parents=True)
            module.write_bytes(b"from . import a\nX = f'{MOD_NAME}'\n")
            self.assertEqual([p.kind for p in brand.check(['new.py'])], ['import'])
            self.assertEqual(brand.apply(), (['src/lockstep/launcher/new.py'], []))
            self.assertEqual((brand.check(['new.py']), module.read_bytes()),
                             ([], b"from . import a\nfrom .modname import MOD_NAME\nX = f'{MOD_NAME}'\n"))
        for path in LAUNCHER.glob('*.py'):
            text = path.read_text(encoding='utf-8')
            if 'MOD_NAME' in text and path.stem not in ('modname', 'progresswin'):
                names = {alias.name for node in ast.parse(text).body if isinstance(node, ast.ImportFrom) and node.module == 'modname'
                         for alias in node.names}
                self.assertIn('MOD_NAME', names, path.name)


class Apostrophe(unittest.TestCase):
    """The name's apostrophe ends a text in most languages: once through each of them."""

    def test_x4s_lua(self):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(unpack_returned_tuples=True)
        for name in ('native_gate_lobby.lua', 'native_gate_syncview.lua', 'native_gate_probe.lua'):
            chunk = lua.eval('function(text, name) return loadstring(text, name) end')(
                (ROOT / 'tools' / 'dev' / name).read_text(encoding='utf-8'), name)
            self.assertNotIsInstance(chunk, tuple, chunk)                    # (nil, why): X4 would have no Multiplayer page
        lua.execute((ROOT / 'tools' / 'dev' / 'native_gate_syncview.lua').read_text(encoding='utf-8'))
        self.assertEqual(lua.eval('X4LAN_SYNCVIEW.MOD_NAME'), NAME)          # Steam's friends list
        self.assertEqual(discord_rpc.build_activity('loading')['details'], NAME)

    def test_x4s_extensions_page(self):
        for text in (steamplay.RELEASE.content(), steamplay.MENU_CONTENT, extension.CONTENT, extension.CONTENT_STORY):
            head = ET.fromstring(text)
            self.assertIn(head.get('id'), ('x4online_menu', 'x4mp_playtest_menu', 'x4_lan_lab'))      # the ids stay
            self.assertEqual(head.get('author'), NAME)
        self.assertEqual(ET.fromstring(steamplay.RELEASE.content()).get('name'), f'{NAME} (menu)')
        self.assertEqual(ET.fromstring(extension.CONTENT).get('name'), NAME)

    def test_the_question_before_an_uninstall(self):
        """Python text in a command line in the installer: no quote of either kind may end it."""
        asks = msi.confirm_uninstall_code(NAME)
        self.assertFalse(set('"[]{}') & set(asks))
        texts = [node.value for node in ast.walk(ast.parse(asks)) if isinstance(node, ast.Constant) and isinstance(node.value, str)]
        self.assertIn(f'Uninstall {NAME}?', texts)
        self.assertTrue(any(t.startswith(f'Are you sure you want to uninstall {NAME}?\n') for t in texts), texts)
        said = asks.replace('c.windll.user32.MessageBoxW(0,', 'print(').replace(',0x134)==6', ')')
        if os.name == 'nt':   # the line as Windows Installer starts it, with print in the message box's place
            done = subprocess.run(f'"{sys.executable}" -c "{said}"', capture_output=True, text=True, timeout=60)
            self.assertIn(f'Uninstall {NAME}?', done.stdout, done.stderr)

    @unittest.skipUnless(shell(), 'no sh on this PC')
    def test_the_shell_scripts(self):
        tools = ROOT / 'tools'
        for path in [*(tools / 'linux').iterdir(), *(tools / 'mac').iterdir(), *(tools / 'server_package').glob('server*')]:
            with self.subTest(path.name):
                text = path.read_bytes().replace(b'\r\n', b'\n')             # as the packages have them
                done = subprocess.run([shell(), '-n'], input=text, capture_output=True, timeout=60)
                self.assertEqual(done.returncode, 0, done.stderr)
        for name in ('install.sh', 'uninstall.sh', 'uninstall-native.sh'):    # an option nobody knows: they say so and end
            done = subprocess.run([shell(), (tools / 'linux' / name).as_posix(), '--nope'], capture_output=True, text=True, timeout=60)
            self.assertEqual(done.returncode, 64, done.stderr)
            self.assertIn(NAME, done.stderr)
        self.assertIn('\nName=$MOD_NAME\n', (tools / 'linux/install.sh').read_text(encoding='utf-8'))    # the menu entry

    def test_windows_firewall_and_batch_files(self):
        if os.name == 'nt':
            rule = netplay.firewall_rule(Path('C:/Games') / OLD / 'python' / 'pythonw.exe')
            self.assertIn(f'name="{NAME} ({OLD})" dir=in', rule)             # by its folder, which keeps its name
            self.assertEqual(rule.count('"') % 2, 0)
        for path in (ROOT / 'tools' / 'server_package').glob('*.cmd'):
            self.assertIn(f'\ntitle {NAME} server\n', path.read_text(encoding='utf-8'), path.name)

    def test_the_lobby_servers_page(self):
        text = page.render([], {'games': 0, 'relays': 0})
        self.assertIn(f'<title>{NAME}: lobby</title>', text)
        self.assertIn(f'<h1>{NAME}: public games</h1>', text)

    def test_the_pages_examples_are_json(self):
        for name in ('page_preview_pages.json', 'page_preview_states.json'):
            text = (ROOT / 'tools' / 'dev' / name).read_text(encoding='utf-8')
            self.assertIn(NAME, json.dumps(json.loads(text)))


class Recorder:
    """msilib's place: the rows a release's installer would get, by table."""
    AMD64 = True

    def __init__(self):
        self.rows = {}

    def add_data(self, _db, table, rows):
        self.rows.setdefault(table, []).extend(rows)


class Installer(unittest.TestCase):
    def product(self, name=None):
        tools = types.SimpleNamespace(RELEASE_PATTERN=re.compile('.+'), SESSIONS='sessions', verify=lambda kit: (None, []),
                                      private_files=lambda kit, skip: [], shipped_session_reason=lambda *_: None)
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(msi, 'release_tools', lambda: tools):
            kit = Path(tmp)
            (kit / 'python').mkdir()
            for file, text in (('kit-manifest.json', '{}'), ('helper.pyw', ''), ('python/pythonw.exe', ''),
                               ('release.json', '{"release": "r1", "built": "2027-01-01T12:00:00Z"}')):
                (kit / file).write_text(text, encoding='utf-8')
            return msi.release_product(kit, name)[0]

    def rows(self, product):
        db = Recorder()
        msi.add_kit_python_search(db, None, product, helper=True, release_kit=True)
        kit = types.SimpleNamespace(component='INSTALLDIR')
        msi.add_shortcuts(db, None, ROOT / 'tools', product, kit, True, 'run', release_kit=True)
        return db.rows

    def test_what_it_is_called_and_where_it_lies_are_two_names(self):
        product = self.product()
        self.assertEqual((product.name, product.folder, product.manufacturer), (NAME, 'X4 Online', NAME))
        rows = self.rows(product)
        self.assertIn(('KitPythonDefault', None, '[LocalAppDataFolder]X4 Online\\python', 0), rows['DrLocator'])
        # by these Windows, the launcher and the repair know an installed version of whatever name: never another one
        self.assertEqual(product.upgrade_code, '{8D3B6E2A-41C7-4F95-A0E8-6B19C2D74F31}')
        self.assertEqual(msi.DESKTOP_SHORTCUT_COMPONENT_ID, '{A4C7E291-5B83-4D6E-9F12-7E3A8C5D4B20}')
        self.assertEqual((product.run_value, msi.INSTALL_DIR_KEY, msi.KIT_VERSION_KEY, msi.DESKTOP_SHORTCUT_KEY),
                         ('X4Online', *(f'Software\\X4 Online\\{key}' for key in ('InstallDir', 'Kits', 'DesktopShortcut'))))
        self.assertEqual((progresswin.VERSION_KEY, steamplay.DESKTOP_SHORTCUT_KEY), (msi.KIT_VERSION_KEY, msi.DESKTOP_SHORTCUT_KEY))
        self.assertEqual((steamplay.HELPER_ONLY, steamplay.RELEASE.pipe, steamplay.RELEASE.menu_id),
                         (msi.HELPER_ONLY, 'x4online', 'x4online_menu'))

    def test_an_old_icon_is_found_and_gives_way_to_the_new_one(self):
        rows = self.rows(self.product())
        # found under either name, for the one property: who has an icon gets the new one, who deleted it gets none
        signs = [sign for prop, sign in rows['AppSearch'] if prop == msi.DESKTOP_SHORTCUT_EXISTS]
        names = {row[0]: row[1] for row in rows['Signature']}
        self.assertEqual([names[sign] for sign in signs], [f'X4ONLINE.lnk|{NAME}.lnk', f'X4ONLINE.lnk|{OLD}.lnk'])
        self.assertEqual({row[2] for row in rows['DrLocator'] if row[0] in signs}, {'[DesktopFolder]'})
        made = {row[0]: (row[1], row[2], row[3]) for row in rows['Shortcut']}
        self.assertEqual(made['PlayOnlineDesktop'], ('DesktopFolder', f'X4ONLINE|{NAME}', msi.DESKTOP_SHORTCUT_COMPONENT))
        # the old one goes with the component that makes the new one, and only when it is installed
        gone = {(row[2].split('|')[1], row[3]): (row[1], row[4]) for row in rows['RemoveFile']}
        self.assertEqual(gone.pop((f'{OLD}.lnk', 'DesktopFolder')), (msi.DESKTOP_SHORTCUT_COMPONENT, 1))
        self.assertEqual(sorted(gone), sorted((f'{name}.lnk', 'ProgramMenuFolder') for name in (
            OLD, f'{OLD} (play)', f'{OLD} (second window)', f'{OLD} (repair Steam Play)', f'Remove {OLD}')))
        self.assertEqual(set(gone.values()), {('INSTALLDIR', 1)})
        self.assertFalse(any(NAME in row[2] for row in rows['RemoveFile']))
        self.assertNotIn(2, [row[4] for row in rows['RemoveFile']])           # mode 2 is cleared out (drop_legacy_pyc_removals)

    def test_a_tests_own_copy_leaves_the_players_icon_alone(self):
        product = self.product('A Test Copy')
        self.assertEqual((product.name, product.folder, product.old_names), ('A Test Copy', 'A Test Copy', ()))
        self.assertEqual(self.rows(product)['RemoveFile'], [])

    def test_the_first_window_of_the_new_name_says_what_the_icon_is_called(self):
        """Told by what the version before wrote, whatever its number: nobody has to know which one was the last of the old name."""
        with tempfile.TemporaryDirectory() as tmp:
            kit, shown = Path(tmp), []
            (kit / 'release.json').write_text('{}', encoding='utf-8')
            note = kit / 'repo' / '.local' / steamplay.INSTALLED_VERSION
            note.parent.mkdir(parents=True)

            def update(version):
                steamplay.installed(kit, ['--installed', version, '--upgrade', '{OLD}'], folders=(None, None),
                                    start=lambda path, owner: shown.append(path), locate=lambda: (kit, 'steam'))
                return ' '.join(json.loads(Path(shown[-1]).read_text(encoding='utf-8'))['lines'])
            for before in ('', '0.29.9.5', '0.29.9.8'):
                note.write_text(f'{before}\n{steamplay.INSTALLED_MARK}\n' if before else '', encoding='utf-8')   # as they wrote it
                self.assertIn(f'now called "{NAME}" (before: "{OLD}")', update('0.29.9.9'), before)
                self.assertNotIn(OLD, update('0.30.0'), before)                 # said once

    def test_the_first_window_says_where_else_the_name_changes(self):
        for icon in (True, False):   # who deleted the icon has an entry in Steam and perhaps a pinned one too
            line = progress.installed_snapshot('0.31.0', '0.29.8', upgrade=True, renamed=True, icon=icon)['lines'][-1]
            self.assertEqual('icon' in line, icon)
            self.assertIn(f'is now called "{NAME}" (before: "{OLD}")', line)
            self.assertIn('Your Steam library shows the new name once Steam has been closed for a moment.', line)
            self.assertIn('pinned the mod to the Start menu', line)
            gogs = shop.words(line, shop.GOG)                                  # no Steam there
            self.assertNotIn('Steam', gogs)
            self.assertIn('. If you had pinned the mod to the Start menu', gogs)
        self.assertNotIn(OLD, ' '.join(progress.installed_snapshot('0.31.0', '0.30.0', upgrade=True)['lines']))


class WhatAnOlderVersionLeft(unittest.TestCase):
    EXE, KIT = r'C:\Users\p\AppData\Local\X4 Online\python\pythonw.exe', r'C:\Users\p\AppData\Local\X4 Online'

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.folder = Path(self.tmp.name)

    def old_entry(self, exe=EXE, name=OLD):
        """An entry as 0.29.9.5 wrote it, which its player gave a collection and has played."""
        entry = steamlib.shortcut_entry('-', exe, self.KIT, f'"{self.KIT}\\helper.pyw" --play')
        return dict(entry, AppName=(steamlib.STRING, name), appid=steamlib.int32(steamlib.shortcut_appid(f'"{exe}"', OLD)),
                    LastPlayTime=steamlib.int32(1798800000), tags=(steamlib.MAP, {'0': (steamlib.STRING, 'favorite')}))

    def other(self):
        return steamlib.shortcut_entry('Some Game', r'C:\Games\game.exe', r'C:\Games', '')

    def shortcuts(self, *entries):
        (self.folder / 'shortcuts.vdf').write_bytes(steamlib.write_binary(
            {'shortcuts': (steamlib.MAP, {str(k): (steamlib.MAP, entry) for k, entry in enumerate(entries)})}))

    def entries(self):
        return [entry[1] for entry in steamlib.read_binary((self.folder / 'shortcuts.vdf').read_bytes())['shortcuts'][1].values()]

    def add(self):
        return steamlib.add_shortcut(self.folder, steamlib.SHORTCUT_NAME, self.EXE, self.KIT, f'"{self.KIT}\\helper.pyw" --play')

    def test_steams_entry_gets_the_new_name_and_keeps_its_id(self):
        self.shortcuts(self.other(), self.old_entry())
        self.assertTrue(self.add())
        ours = self.entries()[1]
        self.assertEqual([e['AppName'][1] for e in self.entries()], ['Some Game', NAME])
        # the rest of it as it was; on the id hang the player's picture and collections
        self.assertEqual(ours, dict(self.old_entry(), AppName=(steamlib.STRING, NAME)))
        self.assertFalse(self.add())                                          # once
        # back to an old version, which adds its own beside it, and forward again: one
        self.shortcuts(ours, self.other(), self.old_entry())
        self.assertTrue(self.add())
        self.assertEqual([e['AppName'][1] for e in self.entries()], [NAME, 'Some Game'])

    def test_a_new_entry_has_the_id_the_old_name_gives(self):
        self.shortcuts()
        self.add()
        self.assertEqual(steamlib.int32_of(self.entries()[0]['appid']), steamlib.shortcut_appid(f'"{self.EXE}"', OLD))

    def test_uninstall_and_repair_take_out_both_names(self):
        self.shortcuts(self.old_entry(), self.other(), self.old_entry(name=NAME))
        self.assertEqual(len(steamlib.kit_shortcuts(self.folder, steamlib.SHORTCUT_NAME, self.KIT)), 2)
        self.assertTrue(steamlib.remove_kit_shortcuts(self.folder, steamlib.SHORTCUT_NAME, self.KIT))
        self.assertEqual([e['AppName'][1] for e in self.entries()], ['Some Game'])
        for name in (NAME, OLD):   # who has to do it by hand is told both
            self.assertIn(f'"{name}"', steamplay.STEAM_BY_HAND)
        self.assertEqual(steamplay.STEAM_BY_HAND.count('{pythonw}'), 1)

    def test_our_log_rows_keep_their_words(self):
        """Reports of all versions are searched by the same words."""
        kit, rows = self.folder / 'kit', []
        (kit / 'python').mkdir(parents=True)
        for file in ('kit-manifest.json', 'helper.pyw', 'python/pythonw.exe'):
            (kit / file).write_text('{}', encoding='utf-8')
        config = self.folder / 'userdata' / '12345' / 'config'
        config.mkdir(parents=True)
        steam = steamlib.SteamSetup(kit, configs=lambda: [config], running=lambda: False, log=rows.append)
        self.assertTrue(steam.apply())
        self.assertEqual(steamlib.shortcut_names(config, steamlib.SHORTCUT_NAME, str(kit / 'python' / 'pythonw.exe')), [NAME])
        self.assertTrue(steam.undo())
        self.assertEqual(rows, [f'steam: "{OLD}" is in the library of Steam user 12345',
                                f'steam: "{OLD}" left the library of Steam user 12345'])

    def test_steams_entry_on_linux(self):
        config = self.folder / 'userdata' / '12345' / 'config'
        config.mkdir(parents=True)
        program = self.folder / 'x4-online'
        said = []

        def entry(action, running=()):
            with mock.patch.object(linuxplat, 'steam_roots', lambda home=None: [self.folder]):
                return linuxplat.steam_entry(action, program, out=said.append, running=list(running))

        def there():
            return steamlib.shortcut_names(config, steamlib.SHORTCUT_NAME, str(program))
        file, other = config / 'shortcuts.vdf', steamlib.shortcut_entry('Some Game', '/games/game', '/games', '')
        for action in ('find', 'update', 'remove'):                           # none there: none made, nothing said
            self.assertEqual((entry(action), there(), said), (0 if action == 'remove' else 1, [], []), action)
        for name in (OLD, NAME):
            file.write_bytes(steamlib.write_binary({'shortcuts': (steamlib.MAP, {
                '0': (steamlib.MAP, other), '1': (steamlib.MAP, self.old_entry(str(program), name))})}))
            self.assertEqual((entry('find', [42]), there(), said), (0, [name], []))             # asked also while Steam runs
            self.assertEqual((entry('update', [42]), there()), (0, [name]))    # Steam runs: it would write its own copy back
            if name == OLD:
                self.assertIn('close Steam and run this installer again', said.pop())           # right for the .run file too
                self.assertEqual((entry('update'), there()), (0, [NAME]))
                self.assertIn('controller layout', said.pop())                 # Steam may keep it under the old name
                self.assertIn('renamed (1 of 1', said.pop())
            self.assertEqual((entry('update'), there(), said), (0, [NAME], []))                  # the next one has nothing to do
            self.assertEqual((entry('remove'), there(), entry('find')), (0, [], 1))
            self.assertIn('removed', said.pop())
        file.write_bytes(b'\x00shortcuts\x00\x05what\x00')                   # a file nobody can read: one line, no error of Python
        for action, code in (('find', 1), ('update', 1), ('remove', 0), ('add', 6)):
            self.assertEqual(entry(action), code, action)
            self.assertRegex(said.pop(), r"^Steam's library file .*shortcuts\.vdf cannot be read \(.*\) and stays as it is\."
                             + (f'.*"{NAME}" or "{OLD}", remove it there' if action in ('find', 'remove') else '$'))
            self.assertEqual((said, file.read_bytes()), ([], b'\x00shortcuts\x00\x05what\x00'))

    @unittest.skipUnless(shell(), 'no sh on this PC')
    def test_the_macs_removal_takes_the_launcher_of_either_name(self):
        """Who goes back to an older version keeps the newer one's launcher, and that version's removal takes the record away."""
        desktop, record = self.folder / 'Desktop', self.folder / 'Library/Application Support/X4 Online/installed.txt'
        desktop.mkdir()
        script = self.folder / 'uninstall.command'
        script.write_bytes((ROOT / 'tools/mac/uninstall-crossover.command').read_bytes().replace(b'\r\n', b'\n'))
        for known, code in ((True, 0), (False, 20)):
            for name, maker in ((NAME, 'install-crossover.command'), (OLD, 'install-crossover.command'), ('Mine', 'me')):
                (desktop / f'{name}.command').write_bytes(f'#!/bin/bash\n# made by {maker}\n'.encode())
            if known:   # the record of the old version; CrossOver itself is gone, so only the Mac's side is cleaned
                record.parent.mkdir(parents=True)
                record.write_bytes(f'wine=/none\nbottle=B\nbottle_dir=/none\nlauncher={desktop.as_posix()}/{OLD}.command\n'.encode())
            done = subprocess.run([shell(), script.as_posix()], capture_output=True, text=True, timeout=60,
                                  env=dict(os.environ, HOME=self.folder.as_posix()))
            self.assertEqual(done.returncode, code, done.stdout + done.stderr)
            self.assertEqual([p.name for p in desktop.iterdir()], ['Mine.command'], done.stdout)
            self.assertEqual(done.stdout.count('Removed from the Desktop: '), 2, done.stdout)
            self.assertFalse(record.exists())
        (desktop / f'{NAME}.command').write_text('my own notes', encoding='utf-8')   # not one of ours, whatever its name
        subprocess.run([shell(), script.as_posix()], capture_output=True, timeout=60, env=dict(os.environ, HOME=self.folder.as_posix()))
        self.assertTrue((desktop / f'{NAME}.command').is_file())

    def test_the_icons_on_the_desktop_and_in_the_start_menu(self):
        desktop, menu = self.folder / 'desktop', self.folder / 'menu'
        for folder in (desktop, menu):
            folder.mkdir()
        (menu / f'{OLD} (play).lnk').write_bytes(b'lnk')
        find = lambda: steamplay.installed_shortcut(steamplay.RELEASE, (desktop, menu)).name
        self.assertEqual(find(), f'{OLD} (play).lnk')
        (menu / f'{NAME} (play).lnk').write_bytes(b'lnk')
        (desktop / f'{OLD}.lnk').write_bytes(b'lnk')
        self.assertEqual(find(), f'{NAME} (play).lnk')                        # one of today's first
        for name in (NAME, OLD, 'Other'):
            (desktop / f'{name}.lnk').write_bytes(b'lnk')
        self.assertEqual(find(), f'{NAME}.lnk')
        self.assertTrue(steamplay.remove_desktop_shortcut(desktop=desktop))
        self.assertEqual([p.name for p in desktop.iterdir()], ['Other.lnk'])

    def test_the_rule_of_windows_firewall_counts(self):
        rules = (f'Rule Name:   {OLD} ({OLD})\nEnabled:   Yes\nDirection:   In\nAction:   Allow\n'
                 f'Program:   {self.KIT}\\python\\python.exe\n')
        self.assertTrue(netplay.firewall_allowed(self.EXE, rules_text=rules))   # found by its program: nobody is asked again

    def test_a_sessions_save_of_either_name_is_not_the_players(self):
        save = self.folder / 'save_001.xml.gz'
        for name, session in ((f'{OLD}: the connection was lost', True), (f'{NAME}: the connection was lost', True),
                              (NAME.replace("'", '&apos;') + ': the connection was lost', True),
                              ('My game', False), (f'{NAME} is fun', False)):
            save.write_bytes(gzip.compress(f'<savegame><info><save name="{name}" date="1"/>'.encode()))
            self.assertEqual(profile.of_a_session(save), session, name)

    def test_versions_and_reasons_are_read_under_both_names(self):
        for name in (NAME, OLD):
            self.assertEqual(updatecheck.normalize_version(f'{name} v0.29.0.1-experimental'), '0.29.0.1-experimental')
            line = f'Steam has more rights than {name} on this PC, so X4 cannot reach it. Close Steam.'
            self.assertEqual(progress.plain_reason('FAIL steam: ' + line + '\nOK x4'), line)
        said = steamwhy.refused(steamwhy.ADMIN, '', f'start {NAME} again')
        self.assertIn(NAME, said)
        self.assertEqual(progress.plain_reason(said), said)                   # the launcher's own sentence, whole in the window

    def test_a_gog_player_reads_the_new_name_too(self):
        self.assertIn(f'"{NAME}" icon', shop.words(progress.HELP['launch'][0], shop.GOG))
        self.assertIn(NAME, dict(shop.WORDS)["Single-player is for an X4 that Steam's Play started: start X4 from Steam for that"])

    @unittest.skipUnless(os.name == 'nt' and shutil.which('powershell'), 'Windows PowerShell')
    def test_the_repair_script_finds_both_names(self):
        """Its own functions on a file of ours (the part that looks at this PC is not run)."""
        self.shortcuts(self.old_entry(), self.other(), self.old_entry(name=NAME))
        script = (ROOT / 'tools' / 'X4-Online-repair.ps1').read_bytes().decode('ascii').replace('\r\n', '\n')
        functions, _, rest = script.partition('# the window stays open at the end')
        self.assertTrue(rest)
        (self.folder / 'functions.ps1').write_text(functions, encoding='ascii')
        (self.folder / 'try.ps1').write_text('param($here)\n. (Join-Path $here functions.ps1)\n'
                                             "Repair-Shortcuts (Join-Path $here 'shortcuts.vdf')\n\"$($names -join '|')\"\n", encoding='ascii')
        done = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'RemoteSigned', '-File',
                               str(self.folder / 'try.ps1'), str(self.folder)], capture_output=True, text=True, timeout=120)
        self.assertEqual(done.stdout.split('\n')[:2], ['True', f'{NAME}|{OLD}'], done.stdout + done.stderr)
        self.assertEqual([e['AppName'][1] for e in self.entries()], ['Some Game'])
        self.assertTrue((self.folder / 'shortcuts.vdf.x4online-repair').is_file())
        self.assertEqual(rest.count('foreach ($name in $names)'), 1)          # the shortcuts, once for each name


if __name__ == '__main__':
    unittest.main()
