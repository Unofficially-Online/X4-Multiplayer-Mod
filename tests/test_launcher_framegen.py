"""framegen: X4's own frame generation (AMD FSR 3) on a Linux PC: one line in that player's own chat, the page's words when
X4 ended inside it (gate row 235), and the next multiplayer start without it (row 239). Synthetic profiles and notes; no X4
runs."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tests')]
from lockstep.launcher import exitwhy, framegen, netplay, ownsettings, profile, report  # noqa: E402

CONFIG = '<?xml version="1.0" encoding="UTF-8"?>\n<root>\n  <upmode>{up}</upmode>\n{made}</root>\n'
# the exit row of the three ended games, as the gate writes it: X4's places are those of build 9.00
ROW = ('[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit exit_code=259 teardown=0 filter=none tick=84087 code=00000000 '
       'at=x4lan_gate_64.dll+4be8c6 access=0 data=0 thread=main pilot=live chain=x4lan_gate_64.dll+4be8c6>ntdll.dll+e954>'
       'kernel32.dll+1a2de>winevulkan.dll+11f43>17697a2>175771f>1753a75>176fba1>1771cfc>1773c4a\r\n')
# the same call on Windows (our own game, 29 Dec 2026): the card's driver falls, X4's crash reporter starts, X4 ends with the
# fault's code
FELL = ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_OUTSIDE tick=915 code=c0000005 at=amdvlk64.dll+1963af access=0 '
        'data=256c1dffea0 thread=main mem=free pilot=live chain=amdvlk64.dll+1963af>17697a2>175771f>1753a75>176fba1>'
        '1771cfc>1773c4a>177537e>100dbd9>fa2bb7\r\n')
STOOD = ('[X4LAN] NATIVE_GATE STEP_HANG tick=915 ms=16064 sample=4 where=frame loading=0 main=ntdll.dll+166f44>'
         'crashrpt.dll+1be3>ntdll.dll+16a48e>amdvlk64.dll+1963af>17697a2 frame=ntdll.dll+166474\r\n')


class Folder(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.dir = Path(held.name)
        self.player = self.dir / 'local' / 'player.json'
        kept = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        kept.start()
        self.addCleanup(kept.stop)

    def config(self, made, up='fsr3_native'):
        made = '' if made is None else f'  <fsr3g>{made}</fsr3g>\n'
        (self.dir / 'config.xml').write_text(CONFIG.format(up=up, made=made), encoding='utf-8')
        return self.dir


class ChatLine(Folder):
    def test_only_on_linux_and_only_with_the_made_pictures(self):
        rows = []
        line = framegen.chat_line(self.config('on'), rows.append, 'linux')
        self.assertEqual(line, f"X4LAN_CONFIG.native_gate_chat_told = {{id = {framegen.START}, text = "
                               "'AMD FSR Frame Generation is on. On Linux it has crashed X4 for some players. You can "
                               "turn it off in X4: Settings, Display Settings, AMD FSR, Frame Generation.'}\n")
        self.assertEqual(len(rows), 1)
        self.assertEqual(framegen.chat_line(self.config('on'), rows.append, 'win32'), '')     # Windows, and a Mac's Wine
        self.assertEqual(framegen.chat_line(self.config('off'), rows.append, 'linux'), '')
        self.assertEqual(framegen.chat_line(self.config(None), rows.append, 'linux'), '')     # the upscaling alone
        self.assertEqual(framegen.chat_line(self.dir / 'none', rows.append, 'linux'), '')     # no profile yet
        (self.dir / 'config.xml').write_text('<root><fsr3g>on', encoding='utf-8')
        self.assertEqual(framegen.chat_line(self.dir, rows.append, 'linux'), '')              # a file that does not parse
        self.assertEqual(len(rows), 1)

    def test_the_lobbys_session_carries_it_beside_the_keys(self):
        from types import SimpleNamespace
        from lockstep.launcher import netlobby
        folder, o = self.config('on'), SimpleNamespace(chat_key='F8')
        with mock.patch.object(netlobby.profile, 'profile_dir', lambda number: folder), \
                mock.patch.object(framegen, 'on_linux', lambda platform=None: True):
            text = netlobby.own_chat_lines(o, 45850, lambda line: None)
        self.assertIn('native_gate_chat_keys', text)
        self.assertEqual(text.count('native_gate_chat_told'), 1)
        with mock.patch.object(netlobby.profile, 'profile_dir', lambda number: folder), \
                mock.patch.object(framegen, 'on_linux', lambda platform=None: False):
            self.assertNotIn('native_gate_chat_told', netlobby.own_chat_lines(o, 45850, lambda line: None))

    def test_the_chat_says_it_once_for_an_evening(self):
        """The config line through the chat itself (lupa, native_gate_chat.lua): said, not again behind a Resync, said again
        with another start of the launcher; a system line of this PC only."""
        import test_native_gate_chat as chat
        line = framegen.chat_line(self.config('on'), None, 'linux')

        def start(x, text):
            # X4 keeps the saved values over a Resync, and a text of digits alone comes back as a number
            x.run('for k,v in pairs(X4LAN_CHAT_SAVED or {}) do X4LAN_CHAT_SAVED[k]=tonumber(v) or v end\n'
                  'X4LAN_CONFIG={}\n' + text + 'cfg.native_gate_chat_told=X4LAN_CONFIG.native_gate_chat_told\n'
                  'X4LAN_CHAT.started=false X4LAN_CHAT.hinted=nil X4LAN_CHAT.lines={}'
                  'section=X4LAN_CHAT.start{cfg=cfg,gate=gate,slot=2,clients=3}')
            x.apply(1, ['', '', ''])
            x.update(3)
            return [text for text in chat.chat_texts(x) if 'Frame Generation' in text]
        x = chat.FakeX4(self, cfg={'native_gate_tick_hz': 30})
        self.assertEqual(start(x, line), [framegen.CHAT_TEXT])
        self.assertEqual(start(x, line), [])
        self.assertEqual(start(x, line.replace(f'id = {framegen.START}', 'id = 7')), [framegen.CHAT_TEXT])
        self.assertEqual(start(x, ''), [])
        self.assertEqual(start(x, "X4LAN_CONFIG.native_gate_chat_told = 'no table'\n"), [])


class Ended(Folder):
    def note(self, text):
        path = self.dir / 'client1' / 'x4lan-crash.txt'
        path.parent.mkdir(exist_ok=True)
        path.write_text(text, encoding='utf-8')

    def test_the_why_line_names_x4s_own_frame_generation(self):
        self.assertEqual(exitwhy.reason(3, ROW), 'X4 ended itself inside its own frame generation (AMD FSR 3), in a call to '
                                                 'the graphics driver, exit code 3')
        for other in (ROW.replace('winevulkan.dll', 'vulkan-1.dll'),             # not through Proton's Vulkan layer
                      ROW.replace('>1771cfc>1773c4a', '>1771b00>12a93d0'),       # another place of X4's drawing
                      ROW.replace('what=process_exit', 'what=left')):
            self.assertFalse(exitwhy.in_frame_generation(other))
            self.assertNotIn('frame generation', exitwhy.reason(3, other))

    def test_the_same_end_on_windows_is_a_fault_in_the_card_s_driver(self):
        self.assertEqual(exitwhy.reason(0xC0000005, FELL + STOOD),
                         'X4 crashed inside its own frame generation (AMD FSR 3): an access violation at amdvlk64.dll+1963af '
                         'in step 915; its own crash reporter was at work for at least 16 s, then X4 ended (exit code '
                         '0xc0000005)')
        crash = '[X4LAN] NATIVE_GATE CRASH tick=915 code=c0000005 at=amdvlk64.dll+1963af\r\n'
        other = FELL.replace('amdvlk64.dll+1963af', 'KERNELBASE.dll+1ab53').replace('>1771cfc>1773c4a', '>12ae9d7')
        for code, note in ((1, FELL + STOOD), (9, FELL + STOOD),            # it hung, and the player ended it
                           (0xC0000005, FELL), (0xC0000005 - (1 << 32), FELL), (0xC000041D, FELL),
                           (0xC0000005, FELL + crash), (0xC0000005, FELL + other), (0xC0000005, other + FELL),
                           (0xC0000005, FELL.replace('amdvlk64', 'nvoglv64'))):
            with self.subTest(code=code, note=note):
                self.assertTrue(exitwhy.in_frame_generation(note, code))
                self.assertIn('inside its own frame generation (AMD FSR 3)', exitwhy.reason(code, note))
        later = '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=4000 code=c0000005 at=3dbb36 access=0 chain=3dbb36>12ae9d7\r\n'
        went_on = '[X4LAN] NATIVE_GATE STEP_HANG_END tick=915 ms=17000 samples=4 ended=loop\r\n'
        for code, note in ((1, FELL), (0, FELL), (None, FELL), (0xC0000409, FELL),     # a fault somebody handled
                           (1, FELL + STOOD + went_on), (0xC0000005, FELL + later),    # X4 went on behind it
                           (0xC0000005, FELL.replace('>1771cfc>1773c4a', '>1771b00>12a93d0') + STOOD),
                           (0xC0000005, other), (0xC0000005, '')):
            with self.subTest(code=code, note=note):
                self.assertFalse(exitwhy.in_frame_generation(note, code))
                self.assertNotIn('frame generation', exitwhy.reason(code, note))

    def test_the_page_is_told_of_the_end_on_windows_too(self):
        ended = {'outcome': 'played', 'exited': {'client1': 0xC0000005}}
        self.note(FELL + STOOD)
        self.assertEqual(report.game_end_kind(ended, self.dir), 'crash')
        self.assertEqual(report.frame_generation_end(ended, self.dir), ['client1'])
        self.assertNotIn('Linux', ' '.join(framegen.END_LINES + framegen.OFF_LINES) + framegen.OFF_TEXT)
        self.note(FELL)
        self.assertEqual(report.frame_generation_end(ended, self.dir), ['client1'])
        self.assertEqual(report.frame_generation_end({'outcome': 'played', 'exited': {'client1': 1}}, self.dir), [])

    def test_the_page_is_told_for_an_x4_that_has_ended_so(self):
        self.note(ROW)
        ended = {'outcome': 'played', 'exited': {'client1': 3}}
        self.assertEqual(report.game_end_kind(ended, self.dir), 'crash')
        self.assertEqual(report.frame_generation_end(ended, self.dir), ['client1'])
        self.assertEqual(report.frame_generation_end({'exited': {'client1': 0}}, self.dir), [])
        self.assertEqual(report.frame_generation_end({}, self.dir), [])
        self.assertEqual(report.frame_generation_end(ended, None), [])
        self.note(ROW.replace('winevulkan', 'ntdll'))
        self.assertEqual(report.frame_generation_end(ended, self.dir), [])


class HeldOff(Folder):
    """Row 239: after such an end the multiplayer X4 starts without it, in its own profile only, until the player wants it."""
    def setUp(self):
        super().setUp()
        self.own = self.dir / 'own'
        self.own.mkdir()
        self.root = self.dir / 'multiplayer'
        self.root.mkdir()
        self.said = []
        self.note = self.player.with_name(framegen.FILE)
        for name, value in (('TRY_S', 0.0), ('not_written', False)):
            patch = mock.patch.object(framegen, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def own_config(self, made='on'):
        text = CONFIG.format(up='fsr3_quality', made=f'  <fsr3g>{made}</fsr3g>\n')
        (self.own / 'config.xml').write_text(text, encoding='utf-8')
        return text

    def start(self):
        """One start of the multiplayer X4: its profile made anew. Returns the frame generation setting it plays with."""
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=self.own)
        self.profile = path
        return ownsettings.config_value((path / 'config.xml').read_bytes(), framegen.TAG)

    def x4_sets(self, value):
        text = (self.profile / 'config.xml').read_text(encoding='utf-8')
        (self.profile / 'config.xml').write_text(profile.with_settings(text, [(framegen.TAG, value)]), encoding='utf-8')

    def later(self):
        return mock.patch.object(framegen, 'START', framegen.START + 9)

    def test_off_from_the_next_start_on_and_the_own_profile_untouched(self):
        own = self.own_config()
        self.assertEqual(self.start(), 'on')
        self.assertTrue(framegen.ended(['client1'], self.said.append))
        self.assertEqual(len(self.said), 1)
        for _ in range(3):
            self.assertEqual(self.start(), 'off')
        self.assertIn('off (X4 closed inside it)', profile.last_note)
        self.assertEqual((self.own / 'config.xml').read_text(encoding='utf-8'), own)
        self.assertEqual(ownsettings.config_value((self.profile / 'config.xml').read_bytes(), 'upmode'), 'fsr3_quality')

    def test_no_such_end_changes_nothing(self):
        self.own_config()
        self.assertFalse(framegen.ended([], self.said.append))
        self.assertEqual((self.start(), self.start()), ('on', 'on'))
        self.assertFalse(self.note.exists())
        self.assertEqual(framegen.off_text(), '')

    def test_an_older_pages_switch_still_does_what_it_says(self):
        self.own_config()
        self.start()
        framegen.ended(['client1'])
        self.assertEqual(self.start(), 'off')
        framegen.choose(True)
        self.assertEqual((self.start(), self.start()), ('on', 'on'))
        framegen.choose(False)
        self.assertEqual(self.start(), 'off')
        self.assertEqual(framegen.off_text(), '')              # their own click: no word in the chat
        framegen.choose(True)
        self.assertEqual(self.start(), 'on')

    def test_x4s_own_menu_puts_it_back(self):
        self.own_config()
        self.start()
        framegen.ended(['client1'])
        self.assertEqual(self.start(), 'off')                  # the 'on' of the game that ended is not the player's word
        self.x4_sets('on')
        self.assertEqual((self.start(), self.start()), ('on', 'on'))
        self.assertIn('fsr3g', json.loads((self.profile / ownsettings.OVERRIDES).read_text(encoding='utf-8'))['config'])
        self.assertEqual(framegen.note(), {})
        framegen.ended(['client1'])                            # and it closed inside it again
        self.assertEqual((self.start(), self.start()), ('off', 'off'))

    def test_a_player_without_an_own_profile(self):
        with mock.patch.object(ownsettings, 'own_profile', lambda *a, **k: None):
            def start():
                self.profile = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=profile.FIND_OWN)
                return ownsettings.config_value((self.profile / 'config.xml').read_bytes(), framegen.TAG)
            start()
            self.x4_sets('on')
            self.assertEqual(start(), 'on')
            framegen.ended(['client1'])
            self.assertEqual((start(), start()), ('off', 'off'))
            self.x4_sets('on')
            self.assertEqual((start(), start()), ('on', 'on'))

    def test_a_test_client_is_left_alone(self):
        framegen.ended(['client1'])
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, settings=[(framegen.TAG, 'on')])
        self.assertEqual(ownsettings.config_value((path / 'config.xml').read_bytes(), framegen.TAG), 'on')

    def test_the_players_other_choices_are_never_written(self):
        # it is written without a click, right behind a crash: a file of its own, whatever state player.json is in
        self.player.parent.mkdir()
        for text in ('{"name": "Ada", "sector_loading": true}', '{"name": "Ada"'):
            self.player.write_text(text, encoding='utf-8')
            framegen.ended(['client1'])
            self.assertTrue(framegen.note())
            framegen.choose(True)
            self.assertEqual(framegen.note(), {})
            self.assertEqual(self.player.read_text(encoding='utf-8'), text)
        self.assertEqual([p.name for p in self.player.parent.iterdir()], ['player.json'])   # no temp file left

    def test_a_note_that_cannot_be_written_is_tried_again_at_the_next_start(self):
        self.own_config()
        self.start()
        real, tries = os.replace, []

        def held(source, target):
            if Path(target).name != framegen.FILE:
                return real(source, target)
            tries.append(target)
            raise PermissionError(13, 'held')
        with mock.patch.object(os, 'replace', held):
            self.assertFalse(framegen.ended(['client1'], self.said.append))
            self.assertEqual(len(tries), framegen.TRIES)
            self.assertIn('tried again', self.said[0])
            self.assertEqual(self.start(), 'off')              # off all the same, in this launcher
            self.assertIn('not written yet', profile.last_note)
        self.assertEqual([p.name for p in self.note.parent.iterdir()], [])
        self.assertEqual(self.start(), 'off')
        self.assertTrue(framegen.note().get('written'))
        self.x4_sets('on')
        self.assertEqual(self.start(), 'on')

    def test_a_note_that_cannot_be_read_means_off(self):
        self.own_config()
        self.start()
        framegen.ended(['client1'])
        self.assertEqual(self.start(), 'off')
        before = self.note.read_bytes()
        self.x4_sets('on')
        real = Path.read_text

        def held(path, *a, **k):
            if path.name == framegen.FILE:
                raise PermissionError(13, 'held')
            return real(path, *a, **k)
        with mock.patch.object(Path, 'read_text', held):
            self.assertEqual(self.start(), 'off')
            self.assertIn('cannot be read', profile.last_note)
            self.assertEqual(framegen.off_text(), '')
        self.assertEqual(self.note.read_bytes(), before)
        for broken in ('[]', '{', '{"off": "yes"}'):
            self.note.write_text(broken, encoding='utf-8')
            self.assertEqual(self.start(), 'off')
            self.assertEqual(framegen.note().get('written'), True)   # a whole note in its place: X4's own settings
            self.assertEqual(framegen.off_text(), '')
            self.x4_sets('on')                                       # turn it on again, as behind any such end
            self.assertEqual((self.start(), self.start()), ('on', 'on'))
            self.assertEqual(framegen.note(), {})

    @unittest.skipUnless(sys.platform == 'win32', 'Windows: a file held open cannot be replaced')
    def test_a_file_held_open_on_windows(self):
        self.own_config()
        self.start()
        framegen.ended(['client1'])
        with open(self.note, 'rb'):
            self.assertFalse(framegen.ended(['client1'], self.said.append))
            self.assertEqual(self.start(), 'off')
        self.assertEqual(self.start(), 'off')
        self.assertTrue(framegen.note().get('written'))

    def test_the_chat_says_it_for_one_launcher_only(self):
        self.own_config()
        self.start()
        framegen.ended(['client1'])
        self.start()
        rows = []
        line = framegen.chat_line(self.profile, rows.append, 'linux')
        self.assertIn('off in multiplayer now', line)
        self.assertIn(f'id = {framegen.START}', line)
        self.assertEqual(len(rows), 1)
        self.assertEqual(framegen.chat_line(self.profile, None, 'linux'), line)      # a Resync: the same id, said once
        with self.later():
            self.assertEqual(framegen.chat_line(self.profile, None, 'linux'), '')
        framegen.choose(True)
        self.start()
        self.assertIn('has crashed X4 for some players', framegen.chat_line(self.profile, None, 'linux'))

    def test_the_words_name_x4s_own_settings_not_the_page(self):
        for text in framegen.OFF_LINES[1:] + (framegen.OFF_TEXT,):
            self.assertIn(framegen.WHERE, text)
            self.assertIn('in multiplayer', text)
            self.assertNotIn('page', text)

    def test_the_page_request(self):
        for text, on in (('FRAMEGEN|1', True), ('FRAMEGEN|0', False)):
            self.assertEqual(netplay.parse_request(text), netplay.Request('FRAMEGEN', on=on))
            self.assertEqual(netplay.request_text(netplay.Request('FRAMEGEN', on=on)), text)
        self.assertIsNone(netplay.parse_request('FRAMEGEN|2'))


if __name__ == '__main__':
    unittest.main()
