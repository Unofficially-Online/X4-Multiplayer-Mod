"""The host's page choice "Autosave" (src/lockstep/launcher/autosavechoice.py): every 20 minutes by default, the host's own choice
kept, a game that goes on keeps what it had, and the words of the page's requests (its row: test_native_gate_lobby_views.py). No X4 runs here."""
import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(ROOT / 'tools'))
import build_play_overlay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from lockstep.launcher import autosavechoice, linuxplat, nethost, netkit, netplay  # noqa: E402


class Choice(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.player = Path(folder.name) / 'local' / 'player.json'
        patch = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        patch.start()
        self.addCleanup(patch.stop)

    def test_twenty_minutes_everywhere_without_a_choice(self):
        self.assertEqual((autosavechoice.DEFAULT, autosavechoice.chosen(), build_play_overlay.SAVE_EVERY_MINUTES), (20, 20, 20))
        self.assertEqual(autosavechoice.page_view(), {'minutes': 20})

    def test_the_hosts_choice_is_kept_beside_the_others(self):
        self.player.parent.mkdir(parents=True)
        self.player.write_text(json.dumps({'name': 'Ana'}), encoding='utf-8')
        for minutes in (0, 5, 20):   # off is a choice, and so is today's default
            autosavechoice.choose(minutes)
            self.assertEqual(autosavechoice.chosen(), minutes)
        self.assertEqual(json.loads(self.player.read_text(encoding='utf-8')), {'name': 'Ana', 'autosave': 20})
        for broken in (7, True, '10', None):
            self.player.write_text(json.dumps({'autosave': broken}), encoding='utf-8')
            self.assertEqual(autosavechoice.chosen(), 20, broken)

    def test_a_game_that_goes_on_keeps_what_it_had(self):
        wanted, of = autosavechoice.wanted, autosavechoice.of_recipe
        mark = {autosavechoice.MARK: True}
        self.assertEqual(wanted('', {'autosave': of({'save_every': 0.0, **mark})}), 0)
        self.assertEqual(wanted('', {'autosave': of({'save_every': 2.5, **mark})}), 2.5)   # a test game's Resync
        # an older release's recipe: nobody chose its 15 minutes, nor its none with open places
        for old in ({'save_every': 15.0}, {'save_every': 0}, {}, None):
            self.assertEqual(wanted('', {'autosave': of(old)}), 20, old)
        autosavechoice.choose(30)
        self.assertEqual((wanted('', {'autosave': of({'save_every': 15.0})}), wanted(''), wanted('10', {'autosave': 60}), wanted('off')),
                         (30, 30, 10, 0))

    def test_the_words_of_the_page(self):
        for text in ('HOST|1|3|Friday coop|x4ep1_gamestart_young_gun|company=own|seta=host|p2p=on|autosave=5',
                     'HOST|0|2|Friday coop|autosave=off',
                     'CONTINUE|0|0123456789abcdef|Friday coop|slot=2|mods=1|autosave=60'):
            request = netplay.parse_request(text)
            self.assertIsNotNone(request, text)
            self.assertEqual(request.autosave, text.rpartition('=')[2])
            self.assertEqual(request.name, 'Friday coop')
            self.assertEqual(netplay.parse_request(netplay.request_text(request)), request)
            self.assertIn('autosave=' + request.autosave, netplay.describe(request))
        self.assertEqual(netplay.parse_request('HOST|0|2|Friday coop').autosave, '')
        # no such interval: part of the name, as every unknown last field
        self.assertEqual(netplay.parse_request('HOST|0|2|Friday coop|autosave=7').autosave, '')

    def job(self, text, saved=None):
        request = netplay.parse_request(text)
        flow = types.SimpleNamespace(log=lambda _line: None, keep_autosave=autosavechoice.choose)
        job = types.SimpleNamespace(request=request, saved=saved, flow=flow, config=types.SimpleNamespace(kit='kit'))
        job.autosave_minutes = lambda: nethost.HostJob.autosave_minutes(job)
        return job

    def test_the_session_gets_it_and_only_a_new_game_keeps_it_for_the_next(self):
        asked = []
        with mock.patch.object(netkit, 'session_with_autosave', lambda kit, files, minutes, log: asked.append(minutes) or files):
            use = nethost.HostJob.with_autosave
            use(self.job('HOST|0|2|a'), 'files', False)
            use(self.job('HOST|0|2|a|autosave=10'), 'files', False)
            use(self.job('HOST|0|2|a'), 'files', False)
            use(self.job('CONTINUE|0|0123456789abcdef|a|autosave=5', {'autosave': 60}), 'files', False)
            use(self.job('CONTINUE|0|0123456789abcdef|a', {'autosave': 60}), 'files', False)
            use(self.job('CONTINUE|0|0123456789abcdef|a', {'autosave': None}), 'files', False)
            use(self.job('HOST|0|2|a|autosave=60'), 'files', True)   # the kit's own session
        self.assertEqual((asked, autosavechoice.chosen()), ([20, 10, 10, 5, 60, 10], 10))

    def test_the_overlay_is_built_again_only_for_another_interval(self):
        changed = []
        with mock.patch.object(netkit, 'session_changed', lambda kit, files, changes, log, run: changed.append(changes) or 'new'):
            def ask(minutes, **recipe):
                files = types.SimpleNamespace(recipe=dict(fakes.recipe_for(2, 'a' * 64, 'b' * 64), **recipe))
                return netkit.session_with_autosave('kit', files, minutes, lambda _l: None) == 'new'
            self.assertFalse(ask(20, save_every=20.0))
            self.assertFalse(ask(0, save_every=0))
            self.assertTrue(ask(20, save_every=15.0))
            self.assertTrue(ask(0, save_every=20.0))
            self.assertFalse(ask(20, save_every=0, mixed_platform=True))   # no saving there
            with mock.patch.object(linuxplat, 'is_native_linux', lambda environ=None: True):
                self.assertFalse(ask(20, save_every=0))
            with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'}):   # a server has its own
                self.assertFalse(ask(20, save_every=15.0))
        self.assertEqual(changed, [{'save_every': 20}, {'save_every': 0}])


if __name__ == '__main__':
    unittest.main()
