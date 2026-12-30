"""modfirsts.py: a mod's first settings, which it writes on player 1's person at a start, for every player. Synthetic mods
and folders: that X4 runs the generated script as written is shown by a game, not here."""
import unittest
from unittest import mock
from xml.etree import ElementTree

import test_launcher_inplace_plots as inplace
import test_launcher_modoptions as shared
from lockstep.launcher import extension, modfirsts, mods

HEAR = '<event_cue_signalled cue="md.Setup.GameStart"/>'
FIRST = '<do_if value="not player.entity.$a_ready?">{}</do_if>'
SET = '<set_value name="player.entity.${}" exact="{}"/>'


def cue(name, conditions, actions):
    return f'<cue name="{name}"><conditions>{conditions}</conditions><actions>{actions}</actions></cue>'


def script(name, *cues):
    return f'<?xml version="1.0" encoding="utf-8"?>\n<mdscript name="{name}"><cues>{"".join(cues)}</cues></mdscript>'


class Files(shared.Files):
    def put(self, text, file='a.xml', folder=None):
        md = (folder or self.mod) / 'md'
        md.mkdir(exist_ok=True)
        (md / file).write_text(text, encoding='utf-8')
        mods.activate([self.entry(folder)])

    def names_of(self, *cues):
        self.put(script('A_Mod', *cues))
        return modfirsts.names()


class Names(Files):
    def test_what_a_start_writes_if_it_is_not_there_yet(self):
        write = FIRST.format(SET.format('a_speed', 2) + SET.format('a_ready', 1))
        for hear in (HEAR, '<event_game_loaded/>', f'<check_any>{HEAR}<event_game_loaded/></check_any>',
                     '<event_ui_triggered screen="\'A\'" control="\'Reloaded\'"/>'):
            self.assertEqual(self.names_of(cue('Init', hear, write)), ['$a_ready', '$a_speed'], hear)
        self.assertEqual(self.names_of(cue('Init', "<event_ui_triggered screen=\"'A'\" control=\"'Pressed'\"/>", write)), [])

    def test_the_other_ways_to_ask_whether_it_is_there(self):
        for ask in ('@player.entity.$a_speed == null', 'player.entity.$a_version lt 2', 'not @player.entity.$a_speed?'):
            self.assertEqual(self.names_of(cue('Init', HEAR, f'<do_if value="{ask}">{SET.format("a_speed", 2)}</do_if>')), ['$a_speed'], ask)

    def test_what_is_no_first_setting(self):
        self.assertEqual(self.names_of(cue('Init', HEAR, SET.format('a_always', 1))), [])      # written at every start
        self.assertEqual(self.names_of(cue('Init', HEAR, FIRST.format(
            SET.format('a_asked', '[]') + SET.format('a_work', 'table[]') + SET.format('X4LAN_Own', 1)
            + SET.format('__MOD_USERDATA', 'table[$a = 1]') + '<set_value name="player.entity.{$name}" exact="1"/>'
            + '<set_value name="$mine" exact="player.entity.$a_ready"/>'))), [])
        self.assertEqual(self.names_of(cue('Init', HEAR, FIRST.format(SET.format('a_table', 'table[$x = 1]')))), ['$a_table'])

    def test_a_start_handed_on_to_another_cue_and_another_mod(self):
        write = FIRST.format(SET.format('a_speed', 2))
        self.assertEqual(self.names_of(cue('Init', HEAR, '<signal_cue_instantly cue="Later"/>'), cue('Later', '<event_cue_signalled/>', write)),
                         ['$a_speed'])
        other = self.root / 'mods' / 'b_mod'
        other.mkdir()
        self.put(script('A_Mod', cue('Hear', '<event_ui_triggered screen="\'A\'" control="\'reloaded\'"/>', '<signal_cue_instantly cue="Reloaded"/>'),
                        cue('Reloaded', '<event_cue_signalled/>', '')))
        self.put(script('B_Mod', cue('Menu', '<event_cue_signalled cue="md.A_Mod.Reloaded"/>', write)), folder=other)
        self.assertEqual(modfirsts.names(), [])                                    # the other mod is not in this game
        mods.activate([self.entry(), self.entry(other)])
        self.assertEqual(modfirsts.names(), ['$a_speed'])

    def test_packed_in_a_catalog_and_beside_what_nobody_can_read(self):
        text = script('A_Mod', cue('Init', HEAR, FIRST.format(SET.format('a_speed', 2)))).replace('<cues>', '<cues><!--' + 'x' * (1 << 17) + '-->')
        (self.mod / 'ext_01.cat').write_text(f'md/a.xml {len(text)} 0 {"0" * 32}\n')
        (self.mod / 'ext_01.dat').write_bytes(text.encode())                       # longer than what the scripts' names are read from
        self.put('no xml', 'broken.xml')
        self.put('<diff><add sel="/mdscript"/></diff>', 'patch.xml')
        self.assertEqual(modfirsts.names(), ['$a_speed'])


class Script(Files):
    def test_one_turn_for_each_other_player_once_behind_what_a_resync_gives_back(self):
        root = ElementTree.fromstring(modfirsts.text(['$a_ready', '$a_speed']).encode())
        people = root.findall('cues/cue')
        self.assertEqual([c.get('name') for c in people], [f'Person_{k}' for k in range(2, 9)])
        for k, person in enumerate(people, 2):
            self.assertEqual(person.get('namespace'), 'this')                      # a person of before a Resync keeps its own turn
            self.assertIn(f'not global.$X4LAN_Players.{{{k}}}.{modfirsts.MARK}?', person.find('conditions/check_value').get('value'))
            self.assertIn((f'$p.{modfirsts.MARK}', '1'), [(e.get('name'), e.get('exact')) for e in person.findall('actions/set_value')])
            give = person.find('cues/cue')
            self.assertEqual(give.find('delay').get('exact'), modfirsts.GIVE_AFTER)
            puts = [e for e in give.iter('set_value') if (e.get('name') or '').startswith('$p.')]
            self.assertEqual([(e.get('name'), e.get('exact')) for e in puts], [('$p.{$name}', '$v')])   # the one place, behind 'has it' and 'plain'
            shown = next(e for e in give.iter('do_if') if (e.get('value') or '').startswith('$n le '))
            self.assertEqual(shown.find('set_value').get('exact'), '$p.{$name}')   # the row shows what the person has, not what was meant for it
            self.assertIn('values=%s', give.find('.//debug_text').get('text'))
        self.assertEqual(modfirsts.text([]), '')
        self.assertTrue(modfirsts.OURS.match(modfirsts.MARK))

    def test_it_is_there_for_the_games_mods_alone(self):
        out = self.root / 'out'
        self.assertEqual(modfirsts.write(out), [])
        self.assertFalse(out.exists())
        self.put(script('A_Mod', cue('Init', HEAR, FIRST.format(SET.format('a_speed', 2)))))
        self.assertEqual(modfirsts.write(out), [modfirsts.FILE])
        self.assertIn("['$a_speed']", (out / modfirsts.FILE).read_text(encoding='utf-8'))
        mods.activate([])
        self.assertEqual(modfirsts.write(out), [])                                 # the next game has no such mod
        self.assertFalse((out / modfirsts.FILE).exists())


class InPlace(inplace.TakeWithPlotCopies):
    """An X4 that runs already gets the script with the session, as one started with it does (extension.compose)."""

    def test_the_script_comes_and_goes_with_the_session(self):
        with mock.patch.object(modfirsts, 'names', lambda environ=None: ['$a_speed']):
            self.take([])
        self.assertTrue((self.target / modfirsts.FILE).is_file())
        self.assertIn(modfirsts.FILE, self.game.form_files)
        self.take([])
        self.assertFalse((self.target / modfirsts.FILE).exists())
        self.assertNotIn(modfirsts.FILE, self.game.form_files)

    def test_a_started_x4_has_the_same_script(self):
        overlay, made = self.overlay, []
        (overlay / 'ui').mkdir()
        with mock.patch.object(modfirsts, 'write', lambda target, environ=None: made.append(target) or []), \
                mock.patch.object(extension, 'verify_overlay', lambda o: None), mock.patch.object(extension, 'plot_copies', lambda *a: []), \
                mock.patch.object(extension, 'config_text', lambda *a, **k: ''):
            (overlay / 'ui.xml.files').write_text('', encoding='utf-8')
            target = extension.compose(overlay, self.fresh, 1, 50123, 'a' * 32, 2)
        self.assertEqual(made, [target])


if __name__ == '__main__':
    unittest.main()
