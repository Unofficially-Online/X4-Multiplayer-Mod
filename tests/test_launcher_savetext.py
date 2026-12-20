"""A session save's written-out texts in each player's own language (savetext.py; 18 Dec, a player report: "only some elements
revert the language"). Synthetic catalogs and saves only (no game text): the saver's language is found by matching, whole
lines, lines joined by numbers and punctuation, placeholders and line breaks are put into the PC's language, anything
else (names, references, other elements) stays byte for byte; the copy falls back to the plain file."""
from pathlib import Path
import gzip
import os
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import profile, savetext  # noqa: E402
from test_launcher_newsession import pack  # noqa: E402

EN = ('<?xml version="1.0" encoding="utf-8"?><language id="44"><page id="900">'
      '<t id="1">Boarding Ships</t><t id="2">Boarding large ships.</t><t id="3">Plasma Coil(ware)</t>'
      '<t id="4">Unlocked blueprint %s</t><t id="5">%1 owes %2</t><t id="6">Level</t><t id="7">Very Large</t>'
      '<t id="8">Lounge</t><t id="9">{900,2}</t></page></language>')
DE = ('<?xml version="1.0" encoding="utf-8"?><language id="49"><page id="900">'
      '<t id="1">Schiffe entern</t><t id="2">Große Schiffe entern.</t><t id="3">Plasmaspule</t>'
      '<t id="4">Bauplan freigeschaltet: %s</t><t id="5">%2 schuldet %1 nichts</t><t id="6">Stufe</t><t id="7">Sehr groß</t>'
      '<t id="8">Lounge &amp; Bar</t><t id="9">{900,2}</t></page></language>')

SAVE = ('<?xml version="1.0" encoding="UTF-8"?><savegame><info><player name="Val"/></info><universe>'
        '<component class="navcontext" name="Lounge" id="[0x1]"/>'
        '<component class="ship_s" macro="ship_x" name="{20101,1}" id="[0x2]"/>'
        '<offer id="7" name="14) Boarding Ships" description="Boarding large ships." type="tutorial">'
        '<objective step="1" name="2x Plasma Coil"/><objective step="2" name="Mara Kessa"/>'
        '<objective step="3" name="{900,1}"/></offer>'
        '<log><entry time="5" title="Unlocked blueprint Plasma Coil" text="Level: Very Large[\\012]Boarding Ships"/>'
        '<entry time="6" title="A &amp; B owes C" text="Mara owes Kessa"/></log>'
        '<entry id="Boarding Ships" index="1"/><cue name="Boarding Ships"/></universe></savegame>')


def game_with(root, languages=('044', '049')):
    root = Path(root)
    files = {'044': EN, '049': DE}
    pack(root / '01.cat', [(f't/0001-l{n}.xml', files[n]) for n in languages])
    (root / 'lang.dat').write_text('44\r\n')
    return root


class SaveText(unittest.TestCase):
    def setUp(self):
        savetext._tables.clear()
        self.temp = tempfile.TemporaryDirectory()
        self.game = game_with(Path(self.temp.name) / 'game')

    def tearDown(self):
        savetext._tables.clear()
        self.temp.cleanup()

    def localized(self, own=49, data=SAVE):
        return savetext.localize_bytes(data.encode('utf-8'), self.game, own)

    def test_english_save_on_a_german_pc(self):
        out, note = self.localized()
        text = out.decode('utf-8')
        self.assertEqual(note['source'], 44)
        self.assertIn('name="14) Schiffe entern" description="Große Schiffe entern."', text)
        self.assertIn('name="2x Plasmaspule"', text)                         # a count and a ware's name
        self.assertIn('title="Bauplan freigeschaltet: Plasmaspule"', text)  # a line with a placeholder
        self.assertIn('text="Stufe: Sehr groß[\\012]Schiffe entern"', text)  # line breaks as X4 writes them
        self.assertIn('class="navcontext" name="Lounge &amp; Bar"', text)    # escaped again
        self.assertIn('text="Kessa schuldet Mara nichts"', text)            # numbered placeholders, reordered

    def test_what_stays(self):
        out, _note = self.localized()
        text = out.decode('utf-8')
        for kept in ('name="Mara Kessa"', 'name="{900,1}"', 'name="{20101,1}"', '<entry id="Boarding Ships" index="1"/>',
                     '<cue name="Boarding Ships"/>', '<player name="Val"/>'):
            self.assertIn(kept, text)
        self.assertIn('title="C schuldet A &amp; B nichts"', text)   # a template's own words; names as they were

    def test_own_language_save_is_left_alone(self):
        out, note = self.localized(own=44)
        self.assertEqual(out, SAVE.encode('utf-8'))
        self.assertEqual(note['changed'], 0)

    def test_german_save_on_an_english_pc(self):
        german, _ = self.localized()
        back, note = savetext.localize_bytes(german, self.game, 44)
        self.assertEqual(note['source'], 49)
        self.assertIn('name="14) Boarding Ships"', back.decode('utf-8'))

    def test_a_language_the_game_lacks_changes_nothing(self):
        out, note = self.localized(own=33)
        self.assertEqual(out, SAVE.encode('utf-8'))

    def test_own_language(self):
        self.assertEqual(savetext.own_language(self.game), 44)
        self.assertEqual(savetext.own_language(self.game, 2, {'X4LS_CLIENT_LANGUAGE': '2:49'}), 49)
        self.assertEqual(savetext.own_language(self.game, 1, {'X4LS_CLIENT_LANGUAGE': '2:49'}), 44)
        self.assertIsNone(savetext.own_language(Path(self.temp.name) / 'nothing'))

    def write_save(self, name='s.xml.gz', data=SAVE):
        path = Path(self.temp.name) / name
        with gzip.open(path, 'wb') as f:
            f.write(data.encode('utf-8'))
        return path

    def test_copy_writes_the_profile_copy_only(self):
        source = self.write_save()
        before = source.read_bytes()
        dest = Path(self.temp.name) / 'save_009.xml.gz'
        note = savetext.copy(source, dest, self.game, 49)
        self.assertEqual(source.read_bytes(), before)
        self.assertGreater(note['changed'], 0)
        self.assertIn('Schiffe entern', gzip.open(dest).read().decode('utf-8'))

    def test_copy_falls_back_to_the_plain_file(self):
        source = self.write_save()
        for game, language, env in ((self.game, 44, {}), (None, None, {}), (self.game, 49, {'X4LS_SAVE_TEXT': '0'})):
            dest = Path(self.temp.name) / 'out.xml.gz'
            with mock.patch.dict(os.environ, env):
                savetext.copy(source, dest, game, language)
            self.assertEqual(dest.read_bytes(), source.read_bytes())
        broken = Path(self.temp.name) / 'broken.xml.gz'
        broken.write_bytes(b'not a gzip file')
        dest = Path(self.temp.name) / 'out2.xml.gz'
        note = savetext.copy(broken, dest, self.game, 49)
        self.assertEqual(dest.read_bytes(), b'not a gzip file')
        self.assertIn('off', note)

    def test_prepare_and_stage_put_the_own_language_copy(self):
        source = self.write_save()
        root = Path(self.temp.name) / 'profiles'
        with mock.patch.object(profile, 'refuse_in_use', lambda p: None):
            path = profile.prepare(profile.PROFILES[-1], [], snapshot=source, root=root, game=self.game, language=49)
        staged = path / 'save' / profile.SNAPSHOT_SLOT
        self.assertIn('Schiffe entern', gzip.open(staged).read().decode('utf-8'))
        self.assertGreater(profile.save_text['changed'], 0)
        profile.stage(profile.PROFILES[-1], source, root=root)                      # no game: the plain file
        self.assertEqual(staged.read_bytes(), source.read_bytes())
        profile.stage(profile.PROFILES[-1], source, root=root, game=self.game, language=49)
        self.assertIn('Schiffe entern', gzip.open(staged).read().decode('utf-8'))

    def test_the_report_names_the_language(self):
        from lockstep.launcher import machine
        self.assertEqual(machine.x4_facts(self.game)['language'], 44)

    def test_own_language_early_exit_skips_foreign_catalogs_and_caches_copy(self):
        # 30 distinct English catalog entries + 30 unmatched names (50% match >= STRONG_MATCH_MIN and >= 1/3).
        entries = ''.join(f'<t id="{i}">Catalog Line {i}</t>' for i in range(1, 35))
        en_big = f'<?xml version="1.0" encoding="utf-8"?><language id="44"><page id="900">{entries}</page></language>'
        big_game = Path(self.temp.name) / 'big_game'
        pack(big_game / '01.cat', [('t/0001-l044.xml', en_big), ('t/0001-l049.xml', DE)])
        (big_game / 'lang.dat').write_text('44\r\n')
        offers = ''.join(f'<offer id="{i}" name="Catalog Line {i}"/>' for i in range(1, 31))
        extra = ''.join(f'<offer id="{100 + i}" name="Custom Ship {i}"/>' for i in range(1, 41))
        save_xml = f'<?xml version="1.0" encoding="UTF-8"?><savegame><universe>{offers}{extra}</universe></savegame>'
        src = self.write_save('big.xml.gz', save_xml)

        loaded_langs = []
        orig_text_files = savetext.gamedata.text_files

        def spy_text_files(game_dir, lang):
            loaded_langs.append(lang)
            return orig_text_files(game_dir, lang)

        dest1 = Path(self.temp.name) / 'c1.xml.gz'
        dest2 = Path(self.temp.name) / 'c2.xml.gz'
        with mock.patch.object(savetext.gamedata, 'text_files', side_effect=spy_text_files):
            note1 = savetext.copy(src, dest1, big_game, 44)
            note2 = savetext.copy(src, dest2, big_game, 44)
        self.assertEqual(note1['source'], 44)
        self.assertEqual(note1['changed'], 0)
        self.assertEqual(note2, note1)
        # Only own language (44) was ever unpacked — foreign catalog (49) was skipped completely!
        self.assertEqual(loaded_langs, [44])
        self.assertEqual(dest1.read_bytes(), src.read_bytes())
        self.assertEqual(dest2.read_bytes(), src.read_bytes())


if __name__ == '__main__':
    unittest.main()
