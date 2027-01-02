"""mods-1's open checks (docs/MODS.md): a game without mods is byte for byte the game the tree before the mods feature made
(tools/dev/mods_none_probe.py run on this tree and on the base commit's files: our content.xml, the view's links, the
profile's extensions, the catalogs, the start table, the session key and command; the recipe's code: only additions);
the content hash is the same for the same files on two PCs (file order, path case, line ends of text files); a mod id
with odd characters gives valid XML; X4's stub of a Workshop item beside a hand-placed copy of it. Synthetic folders;
no X4 runs here."""
import difflib
import io
import json
import re
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import extension, game, mods, profile  # noqa: E402

# The commit the mods feature (contrib/ferrite-mods-1) was made on: the release line's tree before it.
BASE = os.environ.get('X4MP_MODS_BASE', 'b1c63e34b')
MODS_COMMIT = os.environ.get('X4MP_MODS_COMMIT', 'c4c95007c')   # 'Mods in multiplayer games'


def git(*args, **options):
    return subprocess.run(['git', '-C', str(ROOT), *args], capture_output=True, **options)


def base_available():
    try:
        return git('cat-file', '-e', f'{BASE}^{{commit}}').returncode == 0
    except OSError:
        return False


def export(commit, folder, paths=('src', 'tools', 'tests')):
    """The files of a commit (git archive) in folder."""
    data = git('archive', '--format=zip', commit, *paths, check=True).stdout
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        archive.extractall(folder)
    return Path(folder)


def probe(tree, work):
    env = {k: v for k, v in os.environ.items() if not k.startswith(('X4LS_', 'X4MP_', 'X4LAN_'))}
    result = subprocess.run([sys.executable, '-I', str(ROOT / 'tools/dev/mods_none_probe.py'), str(tree), str(work)],
                            capture_output=True, text=True, env=env, cwd=str(work.parent))
    if result.returncode:
        raise AssertionError(f'the probe failed on {tree}:\n{result.stderr[-3000:]}')
    return json.loads(result.stdout)


GREYED = 'not a start for a multiplayer game: '


@unittest.skipUnless(base_available(), f'needs the base commit {BASE} in this repository (git)')
class NoModPicked(unittest.TestCase):
    def test_a_game_without_mods_is_the_base_trees_byte_for_byte(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            base = probe(export(BASE, d / 'base-tree'), d / 'work-base')
            mine = probe(ROOT, d / 'work-mine')
            self.assertEqual(sorted(mine), sorted(base))
            # one deliberate change since the base: the Host form lists the starts no multiplayer game takes (tutorials:
            # classify's class '-') greyed with the reason, where the base left them out
            greyed = {sid for sid, why in mine.get('host_refused', {}).items() if why.startswith(GREYED)}
            mine['host_refused'] = {sid: why for sid, why in mine.get('host_refused', {}).items() if sid not in greyed}
            # a second one (host-fast, 18 Dec): one load order, every session's content.xml names the DLCs (optional)
            dlc_rows = re.compile(r'  <dependency id="ego_dlc_[a-z0-9_]+" version="100" optional="true" />\n')
            for key in base:
                if isinstance(mine.get(key), str) and isinstance(base[key], str) and not dlc_rows.search(base[key]):
                    mine[key] = dlc_rows.sub('', mine[key])
            # a third one (26 Dec): a start that needs a DLC names it, for the Host form keeps that DLC on
            self.assertEqual([row.pop('dlc', None) for row in mine['host_starts']], [None, None, None, 'ego_dlc_split'])
            # a fourth one (the owner, 1 Jan): the mod has another name, and our extension's head says it; its id is the old one
            head = re.compile(r'(?<=<content id="x4_lan_lab") name="[^"]*" description="[^"]*" author="[^"]*"')
            for tree in (mine, base):
                named = [key for key, value in tree.items() if isinstance(value, str) and head.search(value)]
                self.assertEqual(sorted(named), ['content_plain', 'content_story'])
                tree.update({key: head.sub('', tree[key]) for key in named})
            for key in sorted(base):
                with self.subTest(part=key):
                    self.assertEqual(mine[key], base[key])
            # the probe saw what it should: an installed mod (not picked) is in no part of the game
            text = json.dumps(mine)
            for name in ('after_the_fall', 'ws_3306781107', 'some_mod', '1234567', '-mods'):
                self.assertNotIn(name, text)
            self.assertNotIn('--start', mine['new_session'])
            self.assertEqual(mine['view_extensions'], ['ego_dlc_split'])

    def test_the_recipe_code_only_adds_the_mods_key_when_there_are_mods(self):
        """build_play_overlay.py writes the recipe: against the base commit only added lines, the mods key behind
        'if used_mods' (game_mods() is [] without active mods; tests/test_launcher_mods.py covers both)."""
        # the mods commit's own diff (later commits renamed source paths in comments and added the companies' keys)
        old = git('show', f'{MODS_COMMIT}^:tools/build_play_overlay.py', check=True).stdout.decode('utf-8').splitlines()
        new = git('show', f'{MODS_COMMIT}:tools/build_play_overlay.py', check=True).stdout.decode('utf-8').splitlines()
        now = (ROOT / 'tools/build_play_overlay.py').read_text(encoding='utf-8')
        self.assertIn("    if used_mods:   # the game's mods", now)
        self.assertIn("        recipe['mods'] = used_mods", now)
        diff = [line for line in difflib.unified_diff(old, new, lineterm='', n=0) if line[:1] in '+-' and line[:3] not in ('+++', '---')]
        self.assertFalse([line for line in diff if line.startswith('-')], diff)
        added = [line[1:].strip() for line in diff]
        self.assertIn('if used_mods:   # the game\'s mods (every player runs exactly these; a joiner compares them before X4 starts)',
                      added)
        self.assertIn("recipe['mods'] = used_mods", added)
        code = [line for line in added if line and not line.startswith(('#', '"""', 'def game_mods', 'if str(ROOT', 'sys.path',
                                                                         'from lockstep', 'return mods.active_record',
                                                                         'used_mods = game_mods()', 'if used_mods', "recipe['mods']"))]
        self.assertFalse([line for line in code if not line.endswith(('"""', ')')) and '=' in line], code)
        with mock.patch.dict(os.environ):
            os.environ.pop(mods.ENV, None)
            sys.path.insert(0, str(ROOT / 'tools'))
            import build_play_overlay
            self.assertEqual(build_play_overlay.game_mods(), [])


def write(folder, files):
    for name, data in files.items():
        path = Path(folder) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return Path(folder)


FILES = {'content.xml': b'<content id="ws_1" version="3"/>', 'ext_01.cat': b'cat\r\nbytes', 'ext_01.dat': b'\x00\x01\r\n',
         'md/one.xml': b'<mdscript>\n <cues/>\n</mdscript>\n', 'aiscripts/two.xml': b'<aiscript/>\n', 'ui/three.lua': b'x = 1\n'}


class ContentHash(unittest.TestCase):
    def test_the_same_files_give_the_same_hash_on_every_pc(self):
        with tempfile.TemporaryDirectory() as d:
            first = mods.content_hash(write(Path(d) / 'a', FILES))
            # another PC: the files written in another order, other times, paths in another case, text with CRLF
            other = {name: data for name, data in reversed(list(FILES.items()))}
            other = {name.upper() if name.startswith('md/') else name: data for name, data in other.items()}
            other['md/ONE.XML'.upper()] = other.pop('MD/ONE.XML')
            other['aiscripts/two.xml'] = b'<aiscript/>\r\n'
            other['ui/three.lua'] = b'x = 1\r\n'
            other['content.xml'] = b'<content id="ws_1" version="3" name="X4 wrote this copy"/>'   # never counted
            second = write(Path(d) / 'b', other)
            os.utime(second / 'ext_01.cat', (1, 1))
            self.assertEqual(mods.content_hash(second), first)
            # but other bytes are other files: a catalog's CRLF is its data, a script's change is a change
            changed = dict(FILES, **{'ext_01.cat': b'cat\nbytes'})
            self.assertNotEqual(mods.content_hash(write(Path(d) / 'c', changed)), first)
            changed = dict(FILES, **{'md/one.xml': b'<mdscript>\n <cues> </cues>\n</mdscript>\n'})
            self.assertNotEqual(mods.content_hash(write(Path(d) / 'e', changed)), first)
            self.assertNotEqual(mods.content_hash(write(Path(d) / 'f', dict(FILES, **{'md/new.xml': b'<x/>'}))), first)

    def test_the_cache_keeps_the_counted_form(self):
        with tempfile.TemporaryDirectory() as d:
            folder = write(Path(d) / 'a', FILES)
            cache = {}
            first = mods.content_hash(folder, cache)
            entry = cache[str(folder / 'ui' / 'three.lua')]
            self.assertEqual(entry[2:], [6, mods.file_digest(folder / 'ui' / 'three.lua')[1], mods.HASH_FORM])
            self.assertEqual(mods.content_hash(folder, cache), first)
            info = (folder / 'ext_01.cat').stat()   # an entry of the form before (mods-1's [size, mtime, sha]): hashed again
            cache = {str(folder / 'ext_01.cat'): [info.st_size, info.st_mtime_ns, '0' * 64]}
            self.assertEqual(mods.content_hash(folder, cache), first)


class OddIds(unittest.TestCase):
    ODD = ['A & B "mod"', 'Ünïcödé 日本 mod', "it's <here>", 'SW Interworlds']

    def test_our_content_xml_and_the_profile_stay_valid_xml(self):
        text = extension.content_text(mod_ids=self.ODD)
        root = ET.fromstring(text.encode('utf-8'))
        self.assertEqual([dep.get('id') for dep in root.findall('dependency') if dep.get('id')], self.ODD)
        root = ET.fromstring(profile.content_xml(['ego_dlc_split', *self.ODD, 'a &amp; b', 'x4_lan_lab']).encode('utf-8'))
        self.assertEqual([e.get('id') for e in root.findall('extension')][:7],
                         ['ego_dlc_split', *self.ODD, 'a & b', 'x4_lan_lab'])   # an id still escaped from its content.xml
        self.assertEqual(profile.content_xml(['ego_dlc_split', 'x4_lan_lab']),   # plain ids: as before
                         '<?xml version="1.0"?><content><extension id="ego_dlc_split" enabled="true" />'
                         '<extension id="x4_lan_lab" enabled="true" /><extension id="ego_dlc_ventures" enabled="false" /></content>\n')

    def test_a_mods_odd_id_and_name_on_this_pc(self):
        with tempfile.TemporaryDirectory() as d:
            install = Path(d) / 'X4'
            write(install / 'extensions' / 'odd_mod', {
                'content.xml': "<?xml version='1.0' encoding='utf-8'?><content id='A &amp; B' name='Ünïcödé\tmod' version='2'/>"
                .encode('utf-8'), 'ext_01.cat': b'x'})
            write(install / 'extensions' / 'bad name!', {'content.xml': b'<content id="x"/>', 'ext_01.cat': b'x'})
            found = mods.installed(install)
            self.assertEqual(sorted(found), ['odd_mod'])   # a folder name X4 Online cannot link safely is not listed
            entry = found['odd_mod']
            self.assertEqual((entry['id'], entry['name'], entry['version']), ('A & B', 'Ünïcödémod', '2'))
            record = mods.valid_record(mods.record([mods.with_hash(entry)]))
            self.assertEqual(record[0]['id'], 'A & B')
            with mock.patch.dict(os.environ):
                mods.activate([mods.with_hash(entry)])
                self.assertEqual(mods.ids(), ['A & B'])
                self.assertIn('<dependency id="A &amp; B" optional="true" />', extension.content_text())
                mods.activate([])

    def test_compose_writes_utf8(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(extension, 'content_text', return_value='<content id="日本"/>\n'):
            target = Path(d) / 'ext' / extension.EXTENSION_ID
            target.mkdir(parents=True)
            (target / 'content.xml').write_text(extension.content_text(), encoding='utf-8')   # as compose writes it
            self.assertEqual((target / 'content.xml').read_bytes().decode('utf-8').strip(), '<content id="日本"/>')
        source = (ROOT / 'src/lockstep/launcher/extension.py').read_text(encoding='utf-8')
        self.assertIn("write_text(content_text(after_dlcs), encoding='utf-8')", source)


class StubBesideHandCopy(unittest.TestCase):
    STUB = b'<content id="ws_3306781107" name="" version="0" error="not downloaded"/>'

    def install(self, d, copy_name):
        install = Path(d) / 'steamapps' / 'common' / 'X4 Foundations'
        write(install / 'extensions' / 'ws_3306781107', {'content.xml': self.STUB})                   # X4's stub
        write(install / 'extensions' / copy_name, {'content.xml': b'<content id="ws_3306781107" name="After the Fall" '
                                                                   b'version="315"/>', 'ext_01.cat': b'cat', 'ext_01.dat': b'dat'})
        write(install / 'extensions' / 'ws_42', {'content.xml': b'<content id="ws_42" version="1"/>'})   # content.xml only
        return install

    def test_the_hand_copy_is_the_mod_whatever_the_order(self):
        for copy_name in ('after_the_fall', 'zz_copy'):   # before and after the stub in the folder's order
            with self.subTest(copy=copy_name), tempfile.TemporaryDirectory() as d:
                install = self.install(d, copy_name)
                found = mods.installed(install)
                self.assertEqual(sorted(found), [copy_name])
                entry = found[copy_name]
                self.assertEqual((Path(entry['path']).name, entry['version'], entry['workshop']), (copy_name, '315', '3306781107'))
                self.assertEqual([r['folder'] for r in mods.page_rows(install, [])], [copy_name])
                # the view links the copy under its own name (a mod's paths may name its folder); the stub is no part of it
                with mock.patch.dict(os.environ):
                    os.environ.pop(game.EXTRA_ENV, None)
                    os.environ.pop('X4LS_UNIVERSE', None)
                    mods.activate([mods.with_hash(entry)])
                    self.assertEqual([(name, path.name) for name, path in game.extra_links(install)],
                                     [(copy_name, copy_name)])
                    mods.activate([])

    def test_x4s_extensions_first_steams_folder_only_fills_gaps(self):
        """X4 installs its Workshop items into its own extensions/ (workshop.py's text): that copy is the mod; Steam's
        content folder (empty for X4 9.00) counts only for an item X4's extensions/ lacks."""
        with tempfile.TemporaryDirectory() as d:
            install = self.install(d, 'after_the_fall')
            steam = install.parents[1] / 'workshop' / 'content' / '392160'
            write(steam / '3306781107', {'content.xml': b'<content id="after_the_fall" name="After the Fall" version="316"/>',
                                         'ext_01.cat': b'new'})
            write(steam / '77', {'content.xml': b'<content id="other" name="Other" version="1"/>', 'ext_01.cat': b'o'})
            found = mods.installed(install)
            self.assertEqual(sorted(found), ['after_the_fall', 'ws_77'])
            self.assertEqual(found['after_the_fall']['version'], '315')
            self.assertEqual(Path(found['ws_77']['path']).name, '77')


# host-fast (18 Dec): these tests keep the older behaviour they were written for: two load orders (a story session's
# and the plain one: X4MP_HOST_ONE_ORDER=0) and a capture beside X4 tried once more with X4 closed after any failure
# (X4MP_HOST_KEEP_OPEN=0). The new defaults are tests/test_launcher_host_fast.py's.
_HOST_FAST_ENV = {'X4MP_HOST_ONE_ORDER': '0', 'X4MP_HOST_KEEP_OPEN': '0', 'X4MP_HOST_PREPARE_LAST': '0'}
_HOST_FAST_SAVED = {}


def setUpModule():
    import os
    for name, value in _HOST_FAST_ENV.items():
        _HOST_FAST_SAVED[name] = os.environ.get(name)
        os.environ[name] = value


def tearDownModule():
    import os
    for name, value in _HOST_FAST_SAVED.items():
        if value is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = value


if __name__ == '__main__':
    unittest.main()
