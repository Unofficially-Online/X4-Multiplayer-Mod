"""The player's own X4 settings copied into the multiplayer profile (ownsettings.py, profile.prepare(own=...)).
Synthetic profiles only: no real user file is read."""
import json
import os
import re
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))

from lockstep.launcher import lobby, ownsettings, profile  # noqa: E402

OWN_CONFIG = '''<?xml version="1.0" encoding="UTF-8"?>
<root>
  <fullscreen>true</fullscreen>
  <borderless>false</borderless>
  <res_width>2560</res_width>
  <res_height>1440</res_height>
  <vsync>true</vsync>
  <frameratetarget>144</frameratetarget>
  <gamma>1.2</gamma>
  <fov>1.1</fov>
  <hudscale>1.25</hudscale>
  <volumemusic>0.3</volumemusic>
  <subtitles>true</subtitles>
  <persistentmousesteering>true</persistentmousesteering>
  <autosave>true</autosave>
  <uisafemode>true</uisafemode>
  <lodfactor>0.25</lodfactor>
  <effectdistance>0.3</effectdistance>
  <trafficdensity>0.1</trafficdensity>
  <autoroll>false</autoroll>
  <aimassist>0</aimassist>
  <nosound>true</nosound>
  <gamespeed>3</gamespeed>
  <configversion>4</configversion>
</root>
'''
OWN_INPUTMAP = '''<?xml version="1.0" encoding="UTF-8"?>
<inputmap version="196">
  <config>
    <param name="invert_steering_pitch" value="true"/>
    <param name="sensitivity_fp_mouse_yaw" value="0.80"/>
    <param name="deadzone" value="20"/>
  </config>
  <action id="INPUT_ACTION_TOGGLEMOUSESTEERING" source="INPUT_SOURCE_KEYBOARD" code="INPUT_KEYCODE_F9"/>
  <range id="INPUT_RANGE_STEERING_PITCH" source="INPUT_SOURCE_JOYAXES" code="INPUT_JOYAXIS_Y_NEG" sgn="1"/>
</inputmap>
'''


def values(path):
    return {el.tag: el.text for el in ElementTree.parse(path).getroot()}


class OwnSettingsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.own = self.tmp / 'own' / '987654321'
        self.own.mkdir(parents=True)
        (self.own / 'config.xml').write_text(OWN_CONFIG, encoding='utf-8')
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP, encoding='utf-8')
        (self.own / 'userdata.xml').write_text('<root><unlock>1</unlock></root>', encoding='utf-8')
        self.root = self.tmp / 'profiles'
        self.root.mkdir()
        env = mock.patch.dict(os.environ, {}, clear=False)
        env.start()
        self.addCleanup(env.stop)
        for key in ('X4LS_OWN_SETTINGS', 'X4LS_OWN_PROFILE'):
            os.environ.pop(key, None)

    def tearDown(self):
        profile.remove_tree(self.tmp)

    def prepare(self, **kw):
        return profile.prepare(profile.PROFILES[0], ['x4_lan_lab'], 1280, 720, root=self.root, own=self.own, **kw)

    def snapshot(self):
        return {p.name: p.read_bytes() for p in self.own.iterdir()}, {p.name: p.stat().st_mtime for p in self.own.iterdir()}

    def test_display_graphics_sound_and_controls_come_over(self):
        path = self.prepare()
        got = values(path / 'config.xml')
        for key, value in (('fullscreen', 'true'), ('res_width', '2560'), ('res_height', '1440'), ('vsync', 'true'),
                           ('frameratetarget', '144'), ('gamma', '1.2'), ('fov', '1.1'), ('hudscale', '1.25'),
                           ('volumemusic', '0.3'), ('subtitles', 'true'), ('persistentmousesteering', 'true')):
            self.assertEqual(got[key], value, key)
        self.assertEqual((path / 'inputmap.xml').read_bytes(), (self.own / 'inputmap.xml').read_bytes())
        self.assertFalse((path / 'userdata.xml').exists())          # unlocks and progress stay the player's
        self.assertIn('config.xml', profile.last_note)
        self.assertIn('inputmap.xml (own profile)', profile.last_note)
        self.assertNotIn('987654321', profile.last_note)            # the lobby log reaches the server: no profile id
        self.assertNotIn(str(self.tmp), profile.last_note)

    def limited(self, on, target):
        text = OWN_CONFIG.replace('<frameratetarget>144</frameratetarget>', target and f'<frameratetarget>{target}</frameratetarget>')
        text = re.sub(r'\s*<frameratelimit>[^<]*</frameratelimit>', '', text).replace('</root>', f'<frameratelimit>{on}</frameratelimit></root>')
        (self.own / 'config.xml').write_text(text, encoding='utf-8')
        before = self.snapshot()
        got = values(self.prepare() / 'config.xml')
        self.assertEqual(self.snapshot(), before)                   # the own X4 keeps its number
        return got['frameratelimit'], got.get('frameratetarget'), "raised to 120" in profile.last_note

    def test_a_frame_limit_below_the_highest_step_rate_is_raised(self):
        """X4 waits for its limit inside the step: one player's 30 held everybody at some 20 steps/s (27 Dec)."""
        for target in ('', '30', '60', '119', '0'):                 # none and 0: X4 takes 60
            with self.subTest(target=target):
                self.assertEqual(self.limited('true', target), ('true', '120', True))   # still on: the menu has no steps
        for on, target in (('true', '120'), ('true', '144'), ('false', '30')):
            with self.subTest(on=on, target=target):
                self.assertEqual(self.limited(on, target), (on, target, False))
        with mock.patch.dict(os.environ, {'X4LS_KEEP_FRAME_LIMIT': '1'}):
            self.assertEqual(self.limited('true', '30'), ('true', '30', False))

    def test_frame_generation_counts_into_the_limit(self):
        """X4 divides its limit by the pictures it makes of a drawn one: 120 with NVIDIA's four is 30 steps/s."""
        def lifted(target, **made):
            rows = ''.join(f'<{tag}>{value}</{tag}>' for tag, value in made.items())
            text, note = ownsettings.lift_frame_limit(f'<root><frameratelimit>true</frameratelimit><frameratetarget>{target}'
                                                      f'</frameratetarget>{rows}</root>')
            return ownsettings.config_values(text.encode('utf-8'))['frameratetarget'], bool(note)
        self.assertEqual(lifted(120, fsr3g='off', dlssg='off'), ('120', False))
        self.assertEqual(lifted(120, fsr3g='on', dlssg='off'), ('240', True))
        self.assertEqual(lifted(144, fsr3g='off', dlssg='auto'), ('480', True))
        self.assertEqual(lifted(500, fsr3g='on', dlssg='auto'), ('500', False))

    def test_the_raised_limit_is_no_change_the_player_made(self):
        self.limited('true', '30')
        self.assertEqual(self.limited('true', '30'), ('true', '120', True))
        folder = self.prepare()
        self.assertEqual(json.loads((folder / ownsettings.OVERRIDES).read_text(encoding='utf-8'))['config'], {})
        self.assertEqual(ownsettings.last_held, [])
        (folder / 'config.xml').write_text(profile.with_settings((folder / 'config.xml').read_text(encoding='utf-8'),
                                                                 [('frameratetarget', '45')]), encoding='utf-8')   # set in a game
        self.assertEqual(self.limited('true', '30'), ('true', '120', True))

    def test_session_settings_stay_the_sessions(self):
        got = values(self.prepare() / 'config.xml')
        self.assertEqual(got['autosave'], 'false')
        self.assertEqual(got['uisafemode'], 'false')
        self.assertEqual(got['lodfactor'], '0.25')                 # drawn detail only: the player's own
        self.assertEqual(got['aimassist'], '0')                    # each player's own since 17 Dec (pstk_own_option)
        self.assertEqual(got['autoroll'], 'false')                 # and since 25 Dec (pilot_stock/c_kept_flight.h)
        for key in ('effectdistance', 'trafficdensity', 'nosound', 'gamespeed', 'configversion'):
            self.assertNotIn(key, got, key)
        self.assertTrue({'aimassist', 'forceshootatcursor', 'autoroll'}.isdisjoint(ownsettings.SESSION_CONFIG))
        self.assertTrue(ownsettings.SESSION_CONFIG.isdisjoint({'res_width', 'fullscreen', 'fov', 'hudscale'}))

    def test_client_config_still_wins(self):
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=self.own, settings=[('gamma', '0.9')])
        self.assertEqual(values(path / 'config.xml')['gamma'], '0.9')

    def test_the_ui_memory_survives_every_prepare(self):
        """9 Dec: X4's help windows (the map's priority orders one) came back after each install: uidata.xml, where X4
        remembers what was shown and dismissed, went with the profile at every prepare. Now it stays byte-equal."""
        path = self.prepare()
        written = b'<?xml version="1.0"?>\r\n<uidata><seen id="helpoverlay_map_orders" v="1"/></uidata>\r\n'
        (path / 'uidata.xml').write_bytes(written)                                   # what the player's X4 wrote
        (self.own / 'uidata.xml').write_bytes(b'<uidata><own/></uidata>')             # the own one does not win then
        before = self.snapshot()
        for _ in range(2):
            path = self.prepare()
            self.assertEqual((path / 'uidata.xml').read_bytes(), written)
        self.assertEqual(self.snapshot(), before)                                     # the own profile only read

    def test_a_new_profile_takes_the_players_own_ui_memory_once(self):
        own = b'<uidata><seen id="helpoverlay_map_orders" v="1"/></uidata>'
        (self.own / 'uidata.xml').write_bytes(own)
        before = self.snapshot()
        path = self.prepare()
        self.assertEqual((path / 'uidata.xml').read_bytes(), own)
        self.assertEqual(self.snapshot(), before)
        (path / 'uidata.xml').write_bytes(b'<uidata><mp/></uidata>')                 # changed in multiplayer: kept
        self.assertEqual((self.prepare() / 'uidata.xml').read_bytes(), b'<uidata><mp/></uidata>')

    def test_a_test_clients_profile_keeps_no_ui_memory(self):
        path = profile.prepare(profile.PROFILES[0], ['x4_lan_lab'], 1280, 720, root=self.root)
        (path / 'uidata.xml').write_bytes(b'<uidata/>')
        path = profile.prepare(profile.PROFILES[0], ['x4_lan_lab'], 1280, 720, root=self.root)
        self.assertFalse((path / 'uidata.xml').exists())                              # a test lane starts as before

    def test_own_profile_is_only_read(self):
        before = self.snapshot()
        self.prepare()
        self.prepare()
        self.assertEqual(self.snapshot(), before)

    def play_and_change(self, path, config_edits=(), inputmap=None, extra=''):
        """What a multiplayer game leaves: X4 rewrites config.xml (numbers as X4 writes them, settings the import did
        not write filled in), the player's edits in X4's options."""
        config = (path / 'config.xml').read_text(encoding='utf-8').replace('<volumemusic>0.3<', '<volumemusic>0.30<')
        for old, new in config_edits:
            assert old in config, old
            config = config.replace(old, new)
        config = config.replace('</root>', '<globallightscale>1.0</globallightscale>' + extra + '</root>')
        (path / 'config.xml').write_text(config, encoding='utf-8')
        if inputmap is not None:
            (path / 'inputmap.xml').write_text(inputmap, encoding='utf-8')

    def test_settings_changed_in_multiplayer_stay(self):
        path = self.prepare()
        self.play_and_change(path, [('<res_width>2560<', '<res_width>1920<'), ('<volumemusic>0.30<', '<volumemusic>0.75<')],
                             OWN_INPUTMAP.replace('F9', 'F10'), '<stardustintensity>0.2</stardustintensity>')
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual(got['res_width'], '1920')               # changed in multiplayer: kept
        self.assertEqual(got['volumemusic'], '0.75')
        self.assertEqual(got['gamma'], '1.2')                    # not changed there: the own profile's
        self.assertEqual(got['stardustintensity'], '0.2')        # only the multiplayer config has it: it stays
        self.assertIn('F10', (path / 'inputmap.xml').read_text(encoding='utf-8'))
        self.assertIn('2 changed in multiplayer', profile.last_note)
        self.assertIn('inputmap.xml (changed in multiplayer)', profile.last_note)
        # the next game changes nothing: the overrides stay (X4 rewrote the file again)
        self.play_and_change(path)
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual((got['res_width'], got['volumemusic']), ('1920', '0.75'))
        self.assertIn('F10', (path / 'inputmap.xml').read_text(encoding='utf-8'))
        overrides = json.loads((path / ownsettings.OVERRIDES).read_text(encoding='utf-8'))
        self.assertEqual(sorted(overrides['config']), ['res_width', 'volumemusic'])

    def test_a_newer_single_player_change_wins_and_ends_the_override(self):
        path = self.prepare()
        self.play_and_change(path, [('<res_width>2560<', '<res_width>1920<'), ('<volumemusic>0.30<', '<volumemusic>0.75<')],
                             OWN_INPUTMAP.replace('F9', 'F10'))
        # then the player changes the resolution and a key in single player (the music volume stays as it was there)
        (self.own / 'config.xml').write_text(OWN_CONFIG.replace('<res_width>2560<', '<res_width>3440<'), encoding='utf-8')
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('F9', 'F11'), encoding='utf-8')
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual(got['res_width'], '3440')               # single player's newer change
        self.assertEqual(got['volumemusic'], '0.75')             # still the multiplayer change
        self.assertIn('F11', (path / 'inputmap.xml').read_text(encoding='utf-8'))
        self.assertIn('single player changed since: res_width', profile.last_note)
        path = self.prepare()                                     # the ended override does not come back
        self.assertEqual(values(path / 'config.xml')['res_width'], '3440')

    def test_x4s_own_rewrite_is_no_change(self):
        path = self.prepare()
        self.play_and_change(path)                               # 0.3 written back as 0.30, globallightscale filled in
        path = self.prepare()
        self.assertNotIn('changed in multiplayer', profile.last_note)
        self.assertEqual(json.loads((path / ownsettings.OVERRIDES).read_text(encoding='utf-8'))['config'], {})
        (self.own / 'config.xml').write_text(OWN_CONFIG.replace('<volumemusic>0.3<', '<volumemusic>0.1<'), encoding='utf-8')
        self.assertEqual(values(self.prepare() / 'config.xml')['volumemusic'], '0.1')

    def test_enforced_settings_stay_the_sessions(self):
        path = self.prepare()
        self.play_and_change(path, [('<autosave>false<', '<autosave>true<'),
                                    ('<speaktargetname>false<', '<speaktargetname>true<')],
                             extra='<emergencyeject>false</emergencyeject><gamespeed>4</gamespeed>')
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual((got['autosave'], got['speaktargetname']), ('false', 'false'))
        self.assertNotIn('emergencyeject', got)
        self.assertNotIn('gamespeed', got)
        # emergencyeject and gamespeed: the import did not write them, X4 does not fill them in, so the player set them
        self.assertIn('kept the same for every player (not changed): autosave, emergencyeject, gamespeed, speaktargetname',
                      profile.last_note)
        self.assertEqual(ownsettings.last_held, ['autosave', 'emergencyeject', 'gamespeed', 'speaktargetname'])

    def test_the_flight_options_are_each_players_own(self):
        """From the player's own X4 or turned in a multiplayer game: they stay theirs, and nothing is said about them."""
        (self.own / 'config.xml').write_text(
            OWN_CONFIG.replace('</root>', '<collisionassist>false</collisionassist><toggleboost2>true</toggleboost2></root>'),
            encoding='utf-8')
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual((got['collisionassist'], got['toggleboost2']), ('false', 'true'))
        self.play_and_change(path, [('<collisionassist>false<', '<collisionassist>true<'),
                                    ('<toggleboost2>true<', '<toggleboost2>false<')])
        got = values(self.prepare() / 'config.xml')
        self.assertEqual((got['collisionassist'], got['toggleboost2']), ('true', 'false'))
        self.assertEqual(ownsettings.last_held, [])

    def test_stop_ship_in_menus_counts_only_as_set_in_multiplayer(self):
        """X4 writes its default (a menu stops the ship) into every config.xml: it stays home; the choice made in a
        multiplayer game is kept, whatever the own X4 says or changes to."""
        def own(value):
            (self.own / 'config.xml').write_text(
                OWN_CONFIG.replace('</root>', f'<stopshipinmenu>{value}</stopshipinmenu></root>'), encoding='utf-8')

        def now():
            path = self.prepare()
            self.assertEqual(ownsettings.last_held, [])
            return path, values(path / 'config.xml')['stopshipinmenu']
        own('true')
        path, got = now()
        self.assertEqual(got, 'false')
        self.play_and_change(path)                                               # a game that leaves it alone
        path, got = now()
        self.assertEqual(got, 'false')
        self.play_and_change(path, [('<stopshipinmenu>false<', '<stopshipinmenu>true<')])
        path, got = now()
        self.assertEqual(got, 'true')
        own('false')
        self.play_and_change(path)
        path, got = now()
        self.assertEqual(got, 'true')
        self.play_and_change(path, [('<stopshipinmenu>true<', '<stopshipinmenu>false<')])
        self.assertEqual(now()[1], 'false')

    def test_auto_roll_turned_in_a_multiplayer_game_is_kept(self):
        """X4's options menu writes the element; the next start brings it back, off and on again."""
        path = self.prepare()
        self.play_and_change(path, [('<autoroll>false<', '<autoroll>true<')])
        path = self.prepare()
        self.assertEqual(values(path / 'config.xml')['autoroll'], 'true')
        self.assertEqual(ownsettings.last_held, [])
        self.play_and_change(path, [('<autoroll>true<', '<autoroll>false<')])
        self.assertEqual(values(self.prepare() / 'config.xml')['autoroll'], 'false')

    def test_session_settings_x4_fills_in_are_not_the_players(self):
        path = self.prepare()
        self.play_and_change(path, extra='<aimassist>1</aimassist><configversion>5</configversion><effectdistance>0.5</effectdistance>')
        self.prepare()
        self.assertEqual(ownsettings.last_held, [])              # X4's config upgrade writes these (0x121d130)

    def test_a_session_param_changed_in_multiplayer_is_said_not_dropped_in_silence(self):
        """The player changes yaw into roll in a game, X4 adds its line to inputmap.xml: it stays the session's (the
        replayed control path reads it), and the next start says so."""
        path = self.prepare()
        deadzone = '    <param name="deadzone" value="20"/>\n'
        self.play_and_change(path, inputmap=OWN_INPUTMAP.replace(
            deadzone, deadzone + '    <param name="yaw_into_roll" value="2"/>\n'))
        path = self.prepare()
        got = (path / 'inputmap.xml').read_text(encoding='utf-8')
        self.assertNotIn('yaw_into_roll', got)
        self.assertEqual(got, OWN_INPUTMAP)
        self.assertIn('inputmap.xml (own profile)', profile.last_note)            # nothing else changed there
        self.assertIn('kept the same for every player (not changed): yaw_into_roll', profile.last_note)
        self.assertIn('Yaw into roll', ownsettings.held_notice())
        self.play_and_change(path)                                               # the next game leaves it alone
        self.prepare()
        self.assertEqual(ownsettings.last_held, [])

    def test_adaptive_mouse_steering_is_the_players_own(self):
        """6 Dec 2026: the own profile's value comes over, and a change made in a game stays (3 Dec, "I keep changing
        settings but it doesn't stick": every start took the line out, so X4's default, on, always held)."""
        name, deadzone = 'mouse_steering_adaptive', '    <param name="deadzone" value="20"/>\n'
        value = lambda path: ownsettings.map_params((path / 'inputmap.xml').read_bytes()).get(name)
        own = lambda v: OWN_INPUTMAP.replace(deadzone, deadzone + f'    <param name="{name}" value="{v}"/>\n')
        for v in ('false', 'true'):
            (self.own / 'inputmap.xml').write_text(own(v), encoding='utf-8')
            path = self.prepare()
            self.assertEqual((value(path), (path / 'inputmap.xml').read_text(encoding='utf-8')), (v, own(v)))
            self.assertEqual(ownsettings.last_held, [])
        self.play_and_change(path, inputmap=own('false'))        # turned off in a game, the own profile has it on
        path = self.prepare()
        self.assertEqual((value(path), ownsettings.last_held), ('false', []))
        self.play_and_change(path)
        self.assertEqual(value(self.prepare()), 'false')         # and at the start after
        self.assertEqual((self.own / 'inputmap.xml').read_text(encoding='utf-8'), own('true'))

    def test_adaptive_joystick_steering_is_the_players_own(self):
        """9 Dec 2026: a pad player's adaptive joystick steering comes over (until then every start took the line out, so
        X4's loader turned it on for the missing line, where X4's own input profiles write it off: a pad's sideways stick
        rolled where the player's own X4 yawed), and a change made in a
        game stays. X4 reads the switch only where a pad's STEERING_PRIMARY / SECONDARY becomes yaw or roll, which the
        player's own PC records as the axis it gave (lockstep_pilot_stock.h pstk_axis_dispatch)."""
        name, deadzone = 'stick_steering_adaptive', '    <param name="deadzone" value="20"/>\n'
        self.assertNotIn(name, ownsettings.SESSION_PARAMS)
        self.assertNotIn(name, ownsettings.HELD_NAMES)
        value = lambda path: ownsettings.map_params((path / 'inputmap.xml').read_bytes()).get(name)
        own = lambda v: OWN_INPUTMAP.replace(deadzone, deadzone + f'    <param name="{name}" value="{v}"/>\n')
        for v in ('false', 'true'):
            (self.own / 'inputmap.xml').write_text(own(v), encoding='utf-8')
            path = self.prepare()
            self.assertEqual((value(path), (path / 'inputmap.xml').read_text(encoding='utf-8')), (v, own(v)))
            self.assertEqual(ownsettings.last_held, [])
        self.play_and_change(path, inputmap=own('false'))        # turned off in a game, the own profile has it on
        path = self.prepare()
        self.assertEqual((value(path), ownsettings.last_held), ('false', []))
        self.assertIn('1 setting changed in multiplayer', profile.last_note)
        self.play_and_change(path)
        self.assertEqual(value(self.prepare()), 'false')         # and at the start after
        (self.own / 'inputmap.xml').write_text(own('true').replace('"deadzone" value="20"', '"deadzone" value="10"'),
                                               encoding='utf-8')
        self.assertEqual(value(self.prepare()), 'false')         # another setting changed in single player: it stays
        self.assertEqual((self.own / 'inputmap.xml').read_text(encoding='utf-8'),
                         own('true').replace('"deadzone" value="20"', '"deadzone" value="10"'))

    def test_adaptive_joystick_steering_after_a_start_that_held_it(self):
        """The first start after the update: the last game's file has the switch at X4's default (the start before took the
        player's line out, X4 wrote its own back) or as the player turned it there and was told it would not be kept.
        Neither is a change made in multiplayer: the own profile's value comes over, nothing is said."""
        deadzone = '    <param name="deadzone" value="20"/>\n'
        own = lambda v: OWN_INPUTMAP.replace(deadzone, deadzone + f'    <param name="stick_steering_adaptive" value="{v}"/>\n')
        (self.own / 'inputmap.xml').write_text(own('true'), encoding='utf-8')
        for old in ('false', 'true'):
            path = self.prepare()
            stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
            del stamp['session_params']                          # a STAMP written before 9 Dec ...
            entry = stamp['inputmaps']['inputmap.xml']
            for key in ('params', 'own_params'):                 # ... without the switch: that start took it out
                entry[key].pop('stick_steering_adaptive', None)
            (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
            (path / 'inputmap.xml').write_text(own('false' if old == 'false' else 'true'), encoding='utf-8')
            got = self.prepare()
            self.assertEqual(ownsettings.map_params((got / 'inputmap.xml').read_bytes())['stick_steering_adaptive'], 'true')
            self.assertEqual(ownsettings.last_held, [])
            self.assertNotIn('single player changed since', profile.last_note)
            self.assertNotIn('changed in multiplayer', profile.last_note)
            overrides = json.loads((got / ownsettings.OVERRIDES).read_text(encoding='utf-8'))
            self.assertEqual(overrides['params'], {})
            self.assertEqual(json.loads((got / ownsettings.STAMP).read_text(encoding='utf-8'))['session_params'],
                             sorted(ownsettings.SESSION_PARAMS))

    def own_param_comes_over_and_stays(self, name, changed_in_game):
        """A param that is each player's own: both values come over byte for byte, nothing held; changed to
        changed_in_game in a game (the own profile has the other value), it stays at the next two starts."""
        self.root = Path(tempfile.mkdtemp(dir=self.tmp))         # a multiplayer profile of its own
        deadzone = '    <param name="deadzone" value="20"/>\n'
        value = lambda path: ownsettings.map_params((path / 'inputmap.xml').read_bytes()).get(name)
        own = lambda v: OWN_INPUTMAP.replace(deadzone, deadzone + f'    <param name="{name}" value="{v}"/>\n')
        self.assertNotIn(name, ownsettings.SESSION_PARAMS)
        self.assertNotIn(name, ownsettings.HELD_NAMES)
        other = 'true' if changed_in_game == 'false' else 'false'
        for v in (changed_in_game, other):
            (self.own / 'inputmap.xml').write_text(own(v), encoding='utf-8')
            path = self.prepare()
            self.assertEqual((value(path), (path / 'inputmap.xml').read_text(encoding='utf-8')), (v, own(v)))
            self.assertEqual(ownsettings.last_held, [])
        self.play_and_change(path, inputmap=own(changed_in_game))
        path = self.prepare()
        self.assertEqual((value(path), ownsettings.last_held), (changed_in_game, []))
        self.assertIn('1 setting changed in multiplayer', profile.last_note)
        self.play_and_change(path)
        self.assertEqual(value(self.prepare()), changed_in_game)
        self.assertEqual((self.own / 'inputmap.xml').read_text(encoding='utf-8'), own(other))   # the own file untouched

    def former_session_param_after_a_start_that_held_it(self, name, own_value, names_it):
        """The first start after the update: the start before took the line out (its STAMP names the param among the
        session's, or is older than that list), so the last game's file holds X4's default (or the player's change he
        was told would not be kept): not a change made in multiplayer. The own value comes over, nothing is said."""
        self.root = Path(tempfile.mkdtemp(dir=self.tmp))
        deadzone = '    <param name="deadzone" value="20"/>\n'
        own = lambda v: OWN_INPUTMAP.replace(deadzone, deadzone + f'    <param name="{name}" value="{v}"/>\n')
        (self.own / 'inputmap.xml').write_text(own(own_value), encoding='utf-8')
        for left in ('false', 'true'):
            path = self.prepare()
            stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
            if names_it:                                         # a STAMP of 9 Dec with the param still the session's
                stamp['session_params'] = sorted(set(stamp['session_params']) | {name})
            else:                                                # a STAMP written before 9 Dec
                del stamp['session_params']
            entry = stamp['inputmaps']['inputmap.xml']
            for key in ('params', 'own_params'):                 # that start took the line out
                entry[key].pop(name, None)
            (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
            (path / 'inputmap.xml').write_text(own(left), encoding='utf-8')
            got = self.prepare()
            self.assertEqual(ownsettings.map_params((got / 'inputmap.xml').read_bytes())[name], own_value)
            self.assertEqual(ownsettings.last_held, [])
            self.assertNotIn('changed in multiplayer', profile.last_note)
            self.assertNotIn('single player changed since', profile.last_note)
            self.assertEqual(json.loads((got / ownsettings.OVERRIDES).read_text(encoding='utf-8'))['params'], {})

    def test_roll_inversion_is_the_players_own(self):
        """9 Dec 2026: the stick's and direct mouse steering's roll inversions come over. Until then every start took the
        lines out, X4's loader reads a missing line as not inverted, and X4's own profiles say inverted: for nearly every
        player a stick, pad or direct mouse roll went the other way than in his single player. X4 flips those rolls on the
        player's own PC before the record (its device layer for a bound axis, d87d00 / pstk_axis_dispatch for a pad's
        steering axis, d87f70 cases 0x1f / 0x20 before d88a10 for direct mouse steering); the replayed roll reads no set."""
        for name in ('invert_steering_roll', 'invert_direct_mouse_steering_roll'):
            with self.subTest(name=name):
                self.own_param_comes_over_and_stays(name, 'false')
                self.assertIn(name, ownsettings.FORMER_SESSION_PARAMS)
                self.assertEqual(ownsettings.HELD_NAMES.get('invert_mouse_roll'), 'Invert mouse roll')   # still the session's

    def test_roll_inversion_after_a_start_that_held_it(self):
        for name in ('invert_steering_roll', 'invert_direct_mouse_steering_roll'):
            for names_it in (True, False):
                with self.subTest(name=name, names_it=names_it):
                    self.former_session_param_after_a_start_that_held_it(name, 'true', names_it)

    CONTROLLER_OPTIONS = (('togglemouselook', 'true', 'false'), ('gamepadmode', '1', '2'), ('improvedcontrollermode', '1', '0'))

    def test_the_throttle_levers_mode_is_the_players_own(self):
        """A one-way lever keeps its mode after migration from either version of the settings stamp."""
        self.own_param_comes_over_and_stays('bidirectionalthrottle', 'false')
        self.assertIn('bidirectionalthrottle', ownsettings.FORMER_SESSION_PARAMS)
        for names_it in (True, False):
            with self.subTest(names_it=names_it):
                self.former_session_param_after_a_start_that_held_it('bidirectionalthrottle', 'false', names_it)

    def test_controller_options_are_the_players_own(self):
        """9 Dec 2026: toggle mouse look, gamepad mode and controller mode come over, and a change made in a game stays. X4
        reads them where the player's own input becomes what is recorded (the mouse look state's handler, the device layer)
        or in the UI (map and construction cursor, HUD): none is in the settings fingerprint or held."""
        own = OWN_CONFIG.replace('</root>', ''.join(f'  <{t}>{v}</{t}>\n' for t, v, _ in self.CONTROLLER_OPTIONS) + '</root>')
        (self.own / 'config.xml').write_text(own, encoding='utf-8')
        path = self.prepare()
        got = values(path / 'config.xml')
        for tag, mine, _ in self.CONTROLLER_OPTIONS:
            self.assertNotIn(tag, ownsettings.SESSION_CONFIG)
            self.assertNotIn(tag, ownsettings.HELD_NAMES)
            self.assertEqual(got[tag], mine, tag)
        self.assertEqual(ownsettings.last_held, [])
        self.play_and_change(path, [(f'<{t}>{v}<', f'<{t}>{w}<') for t, v, w in self.CONTROLLER_OPTIONS])
        path = self.prepare()
        got = values(path / 'config.xml')
        self.assertEqual({t: got[t] for t, _, _ in self.CONTROLLER_OPTIONS}, {t: w for t, _, w in self.CONTROLLER_OPTIONS})
        self.assertEqual(ownsettings.last_held, [])
        self.assertIn('3 changed in multiplayer', profile.last_note)
        self.play_and_change(path)
        got = values(self.prepare() / 'config.xml')
        self.assertEqual({t: got[t] for t, _, _ in self.CONTROLLER_OPTIONS}, {t: w for t, _, w in self.CONTROLLER_OPTIONS})
        self.assertEqual((self.own / 'config.xml').read_text(encoding='utf-8'), own)

    def test_controller_options_after_a_start_that_held_them(self):
        """The first start after the update: the start before kept them the session's (its STAMP names them, or is older
        than that list), so what the last game's config holds is X4's default or a change the player was told would not
        be kept. It is neither an override nor carried as his: the own value comes over, or X4's default where the own
        config has none."""
        own = OWN_CONFIG.replace('</root>', '  <togglemouselook>false</togglemouselook>\n</root>')
        (self.own / 'config.xml').write_text(own, encoding='utf-8')
        for names_them in (True, False):
            with self.subTest(names_them=names_them):
                self.root = Path(tempfile.mkdtemp(dir=self.tmp))
                path = self.prepare()
                stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
                if names_them:
                    stamp['session_config'] = sorted(set(stamp['session_config']) | ownsettings.FORMER_SESSION_CONFIG)
                else:
                    del stamp['session_config']
                for tag in ownsettings.FORMER_SESSION_CONFIG:   # that start did not write them
                    stamp['wrote'].pop(tag, None)
                    stamp['own_values'].pop(tag, None)
                (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
                config = (path / 'config.xml').read_text(encoding='utf-8')
                for tag in ownsettings.FORMER_SESSION_CONFIG:   # X4 wrote them back, the player turned them in that game
                    config = config.replace(f'<{tag}>false</{tag}>', '')
                (path / 'config.xml').write_text(config, encoding='utf-8')
                self.play_and_change(path, extra='<togglemouselook>true</togglemouselook><gamepadmode>2</gamepadmode>'
                                                 '<improvedcontrollermode>0</improvedcontrollermode>')
                got_path = self.prepare()
                got = values(got_path / 'config.xml')
                self.assertEqual(got.get('togglemouselook'), 'false')             # the own value
                self.assertNotIn('gamepadmode', got)                              # X4's default: not carried
                self.assertNotIn('improvedcontrollermode', got)
                self.assertEqual(ownsettings.last_held, [])
                self.assertNotIn('changed in multiplayer', profile.last_note)
                self.assertEqual(json.loads((got_path / ownsettings.OVERRIDES).read_text(encoding='utf-8'))['config'], {})
                stamp = json.loads((got_path / ownsettings.STAMP).read_text(encoding='utf-8'))
                self.assertTrue(ownsettings.FORMER_SESSION_CONFIG.isdisjoint(stamp['session_config']))
                self.assertNotIn('gamepadmode', stamp.get('carried', []))

    def test_inputmap_settings_are_kept_per_setting(self):
        """The newest change of each inputmap setting wins, from either profile: a param and a key changed in a game,
        another param changed in single player after, then the key changed in single player too."""
        path = self.prepare()
        self.play_and_change(path, inputmap=OWN_INPUTMAP.replace('"deadzone" value="20"', '"deadzone" value="15"')
                             .replace('F9', 'F10').replace('  </config>', '    <param name="invert_fp_yaw" value="true"/>\n  </config>'))
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('value="0.80"', 'value="0.60"'), encoding='utf-8')
        path = self.prepare()
        got = ownsettings.map_params((path / 'inputmap.xml').read_bytes())
        self.assertEqual(got['deadzone'], '15')                       # changed in the game
        self.assertEqual(got['invert_fp_yaw'], 'true')                # only the game's file has it
        self.assertEqual(got['sensitivity_fp_mouse_yaw'], '0.60')     # changed in single player after
        self.assertEqual(got['invert_steering_pitch'], 'true')
        self.assertIn('F10', (path / 'inputmap.xml').read_text(encoding='utf-8'))   # the own file's keys did not change
        self.assertIn('inputmap.xml (changed in multiplayer, 2 settings changed in multiplayer)', profile.last_note)
        self.play_and_change(path)
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('value="0.80"', 'value="0.60"').replace('F9', 'F11'),
                                               encoding='utf-8')
        path = self.prepare()
        text = (path / 'inputmap.xml').read_text(encoding='utf-8')
        self.assertIn('F11', text)                                    # the key: single player's newer change
        self.assertNotIn('F10', text)
        got = ownsettings.map_params(text.encode())
        self.assertEqual((got['deadzone'], got['sensitivity_fp_mouse_yaw']), ('15', '0.60'))   # the params as they were
        self.assertIn('single player changed since: inputmap.xml', profile.last_note)
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('"deadzone" value="20"', '"deadzone" value="25"'),
                                               encoding='utf-8')
        got = ownsettings.map_params((self.prepare() / 'inputmap.xml').read_bytes())
        self.assertEqual(got['deadzone'], '25')                       # single player's newer dead zone
        self.assertIn('single player changed since: inputmap.xml deadzone', profile.last_note)

    def test_a_0_25_2_profile_keeps_its_changes(self):
        """The record of 0.25.2 (an inputmap file kept whole while the own one is unchanged) becomes per setting."""
        stick = lambda v: f'    <param name="stick_steering_adaptive" value="{v}"/>\n  </config>'
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('  </config>', stick('false')), encoding='utf-8')
        path = self.prepare()
        mp = (OWN_INPUTMAP.replace('F9', 'F10').replace('"deadzone" value="20"', '"deadzone" value="15"')
              .replace('  </config>', '    <param name="yaw_into_roll" value="2"/>\n' + stick('true')))
        stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
        own_digest = ownsettings.digest((self.own / 'inputmap.xml').read_bytes())
        stamp['inputmaps'] = {'inputmap.xml': {'wrote': 'feedfeedfeedfeed', 'own': own_digest}}
        (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
        (path / ownsettings.OVERRIDES).write_text(json.dumps({'own': stamp['own'], 'config': {},
                                                              'inputmap': {'inputmap.xml': own_digest}}), encoding='utf-8')
        (path / 'inputmap.xml').write_text(mp, encoding='utf-8')
        (path / (ownsettings.OVERRIDE_MAP % 'inputmap.xml')).write_text(mp, encoding='utf-8')
        path = self.prepare()
        text = (path / 'inputmap.xml').read_text(encoding='utf-8')
        self.assertIn('F10', text)
        self.assertEqual(ownsettings.map_params(text.encode())['deadzone'], '15')
        self.assertNotIn('yaw_into_roll', text)
        self.assertEqual(ownsettings.map_params(text.encode())['stick_steering_adaptive'], 'false')   # 0.25.2 took it out
        self.assertEqual(ownsettings.last_held, ['yaw_into_roll'])                                     # too: the own one
        overrides = json.loads((path / ownsettings.OVERRIDES).read_text(encoding='utf-8'))
        self.assertEqual(list(overrides['bindings']), ['inputmap.xml'])
        self.assertEqual(overrides['params']['inputmap.xml']['deadzone']['value'], '15')
        self.assertNotIn('stick_steering_adaptive', overrides['params']['inputmap.xml'])
        self.play_and_change(path)
        text = (self.prepare() / 'inputmap.xml').read_text(encoding='utf-8')       # and from then on in the new form
        self.assertIn('F10', text)
        self.assertEqual(ownsettings.map_params(text.encode())['deadzone'], '15')

    def test_set_params_keeps_x4s_layout(self):
        crlf = OWN_INPUTMAP.replace('\n', '\r\n').encode()
        out = ownsettings.set_params(crlf, [('deadzone', '5'), ('invert_fp_yaw', 'true')])
        self.assertIn(b'    <param name="deadzone" value="5"/>\r\n', out)
        self.assertIn(b'    <param name="invert_fp_yaw" value="true"/>\r\n  </config>', out)
        self.assertNotIn(b'\r\r', out)
        self.assertEqual(ownsettings.map_params(out)['invert_fp_yaw'], 'true')
        self.assertEqual(ownsettings.bindings_digest(out), ownsettings.bindings_digest(crlf))   # params are not bindings
        self.assertEqual(ownsettings.set_params(b'<inputmap/>', [('deadzone', '5')]), b'<inputmap/>')

    def test_held_notice_names_x4s_options(self):
        self.assertIsNone(ownsettings.held_notice([]))
        text = ownsettings.held_notice(['emergencyeject', 'gamespeed'])
        self.assertIn('Emergency eject, Game speed', text)
        self.assertIn('the same for every player', text)
        profile.prepare(profile.PROFILES[0], ['x'], root=self.root)      # a start without the import clears it
        self.assertEqual(ownsettings.last_held, [])

    def test_overrides_belong_to_their_own_profile(self):
        path = self.prepare()
        self.play_and_change(path, [('<res_width>2560<', '<res_width>1920<')])
        other = self.tmp / 'own' / '555'
        other.mkdir()
        (other / 'config.xml').write_text(OWN_CONFIG, encoding='utf-8')
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=other)
        self.assertEqual(values(path / 'config.xml')['res_width'], '2560')

    def test_an_inputmap_only_the_multiplayer_profile_has_stays(self):
        path = self.prepare()
        (path / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('F9', 'F10'), encoding='utf-8')
        (self.own / 'inputmap.xml').unlink()
        path = self.prepare()
        self.assertIn('F10', (path / 'inputmap.xml').read_text(encoding='utf-8'))

    def test_a_test_lanes_profile_is_not_carried(self):
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)        # a test client's start: no import
        self.assertFalse((path / ownsettings.STAMP).exists())
        (path / 'config.xml').write_text('<root><res_width>960</res_width></root>', encoding='utf-8')
        future = time.time() + 3600
        os.utime(path / 'config.xml', (future, future))
        self.assertEqual(values(self.prepare() / 'config.xml')['res_width'], '2560')

    def test_another_own_profile_is_not_carried(self):
        path = self.prepare()
        future = time.time() + 3600
        os.utime(path / 'config.xml', (future, future))          # X4 wrote it after the import...
        other = self.tmp / 'own' / '555'
        other.mkdir()
        (other / 'config.xml').write_text('<root><res_width>1024</res_width></root>', encoding='utf-8')
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=other)   # ...but this start's source differs
        self.assertEqual(values(path / 'config.xml')['res_width'], '1024')
        self.assertNotIn(str(other), (path / ownsettings.STAMP).read_text(encoding='utf-8'))

    def test_the_window_is_the_own_x4s(self):
        """3 Dec 2026 (a player with three displays): his own config said fullscreen and no resolution (X4's default:
        the display's own) and the multiplayer X4 came up fullscreen at the launcher's 1280x720. A window setting the
        own config lacks now has X4's default, as in his own X4; the display (adapter, gpu) comes over."""
        (self.own / 'config.xml').write_text('<?xml version="1.0"?>\n<root><fullscreen>true</fullscreen><adapter>2</adapter>'
                                             '<gpu>1</gpu><autogpu>false</autogpu><gamma>1.2</gamma></root>\n',
                                             encoding='utf-8')
        got = values(self.prepare() / 'config.xml')
        self.assertEqual((got['fullscreen'], got['adapter'], got['gpu'], got['autogpu']), ('true', '2', '1', 'false'))
        for key in ownsettings.BASE_WINDOW - {'fullscreen'}:
            self.assertNotIn(key, got, key)                            # X4's default: the display's size, its modes
        self.assertEqual((got['autosave'], got['uisafemode'], got['stopshipinmenu']), ('false', 'false', 'false'))

    def test_the_base_window_kept_from_0_25_2_is_not_carried(self):
        """0.25.2 wrote the base's 1280x720 under the own fullscreen; the next start found them in the multiplayer
        config, unchanged, and carried them as settings only the multiplayer profile had. Not any more."""
        (self.own / 'config.xml').write_text('<root><fullscreen>true</fullscreen><gamma>1.2</gamma></root>', encoding='utf-8')
        path = self.prepare()
        stale = {'res_width': '1280', 'res_height': '720', 'borderless': 'false', 'vsync': 'false', 'antialiasing': '0',
                 'confinemouse': 'false'}
        stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
        stamp['wrote'].update(stale)
        (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
        (path / 'config.xml').write_text(profile.with_settings((path / 'config.xml').read_text(encoding='utf-8'),
                                                               sorted(stale.items())), encoding='utf-8')
        got = values(self.prepare() / 'config.xml')
        for key in stale:
            self.assertNotIn(key, got, key)
        self.assertEqual(got['fullscreen'], 'true')
        self.assertNotIn('more from the multiplayer profile', profile.last_note)

    def test_the_order_queue_question_never_asks_again(self):
        """13 Dec, the owner: "the priority order popup keeps showing": X4's map asks its order-queue question while
        config.xml has no orderqueue. The base writes 'keep' (X4's interaction menu while unset); the own answer wins;
        an answer given in a multiplayer game stays at the next start."""
        self.assertEqual(values(self.prepare() / 'config.xml')['orderqueue'], 'keep')       # the own config has none
        self.assertNotIn('more from the multiplayer profile', profile.last_note)
        self.assertEqual(values(self.prepare() / 'config.xml')['orderqueue'], 'keep')       # again, still not carried
        self.assertNotIn('more from the multiplayer profile', profile.last_note)
        lane = profile.prepare(profile.PROFILES[1], ['x4_lan_lab'], 1280, 720, root=self.root)   # a test lane: no import
        self.assertEqual(values(lane / 'config.xml')['orderqueue'], 'keep')
        (self.own / 'config.xml').write_text(OWN_CONFIG.replace('</root>', '  <orderqueue>clear</orderqueue>\n</root>'),
                                             encoding='utf-8')
        path = self.prepare()
        self.assertEqual(values(path / 'config.xml')['orderqueue'], 'clear')                 # the player's own answer
        self.play_and_change(path, config_edits=[('<orderqueue>clear</orderqueue>', '<orderqueue>keep</orderqueue>')])
        self.assertEqual(values(self.prepare() / 'config.xml')['orderqueue'], 'keep')        # changed in a game: kept
        self.assertNotIn('orderqueue', ownsettings.SESSION_CONFIG)

    def test_the_upgrade_from_the_session_setting_asks_nothing(self):
        """The upgrade from a start that kept orderqueue the session's (its STAMP's session_config names it, its base wrote
        none): a value its game left is not carried as the player's (FORMER_SESSION_CONFIG, as togglemouselook on 9 Dec),
        and the base's 'keep' is there: the question does not show."""
        path = self.prepare()
        stamp = json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))
        stamp['session_config'] = sorted(set(stamp['session_config']) | {'orderqueue'})
        stamp['wrote'].pop('orderqueue', None)
        (path / ownsettings.STAMP).write_text(json.dumps(stamp), encoding='utf-8')
        config = (path / 'config.xml').read_text(encoding='utf-8').replace('<orderqueue>keep</orderqueue>',
                                                                            '<orderqueue>clear</orderqueue>')
        (path / 'config.xml').write_text(config, encoding='utf-8')
        self.assertEqual(values(self.prepare() / 'config.xml')['orderqueue'], 'keep')

    def test_a_window_set_in_a_game_stays(self):
        """The player picks borderless and a resolution in X4's options in a game: both stay (borderless the own config
        has: an override; the resolution it lacks: kept from the multiplayer config)."""
        (self.own / 'config.xml').write_text('<root><fullscreen>true</fullscreen><borderless>false</borderless></root>',
                                             encoding='utf-8')
        path = self.prepare()
        self.play_and_change(path, extra='<res_width>1920</res_width><res_height>1080</res_height>')
        config = (path / 'config.xml').read_text(encoding='utf-8').replace('<fullscreen>true<', '<fullscreen>false<')
        (path / 'config.xml').write_text(config.replace('<borderless>false<', '<borderless>true<'), encoding='utf-8')
        got = values(self.prepare() / 'config.xml')
        self.assertEqual((got['fullscreen'], got['borderless'], got['res_width'], got['res_height']),
                         ('false', 'true', '1920', '1080'))
        self.play_and_change(self.prepare())                           # and at the start after
        got = values(self.prepare() / 'config.xml')
        self.assertEqual((got['borderless'], got['res_width']), ('true', '1920'))

    def test_a_test_clients_window_stays_the_launchers(self):
        path = profile.prepare(profile.PROFILES[0], ['x'], 960, 540, root=self.root, borderless=True)
        got = values(path / 'config.xml')
        self.assertEqual((got['res_width'], got['res_height'], got['borderless'], got['fullscreen']), ('960', '540', 'true', 'false'))

    def test_a_players_window_is_never_moved(self):
        from lockstep.launcher import session
        test = session.Options(clients=2, overlay=Path('o'))
        self.assertIsNone(session.window_move(test, 10, False))
        self.assertEqual(session.window_move(test, 21, False), 'grid')          # test windows: onto the grid, once
        self.assertIsNone(session.window_move(test, 25, True))
        shown = session.Options(clients=2, overlay=Path('o'), display=3)
        self.assertEqual(session.window_move(shown, 1, False), 'display')
        player = session.Options(clients=2, overlay=Path('o'), own_window=True)
        self.assertEqual([session.window_move(player, age, False) for age in (1, 21, 60, 600)], [None] * 4)
        self.assertTrue(session.JoinOptions(relay='1.2.3.4:5', token='0' * 32, slot=2, clients=2, arm_at=None,
                                            overlay=Path('o'), snapshot=None, own_settings=profile.FIND_OWN).own_settings)

    def test_broken_own_config_gives_no_test_window(self):
        """15 Dec: an own config.xml that does not parse gave the player the launcher's test window (windowed 1280x720)
        at every start; now X4's defaults, the session's settings forced, the inputmaps imported as before."""
        (self.own / 'config.xml').write_text('<root><res_width>1', encoding='utf-8')
        path = self.prepare()
        got = values(path / 'config.xml')
        for key in ownsettings.BASE_WINDOW:
            self.assertNotIn(key, got, key)
        self.assertEqual((got['autosave'], got['stopshipinmenu']), ('false', 'false'))
        self.assertIn('own config.xml not used', profile.last_note)
        self.assertTrue((path / 'inputmap.xml').is_file())

    def test_switched_off(self):
        with mock.patch.dict(os.environ, {'X4LS_OWN_SETTINGS': '0'}):
            path = self.prepare()
        self.assertEqual(values(path / 'config.xml')['res_width'], '1280')
        self.assertFalse((path / 'inputmap.xml').exists())

    def test_find_only_for_the_real_profiles(self):
        with mock.patch.object(ownsettings, 'own_profile', side_effect=AssertionError('searched')):
            path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=profile.FIND_OWN)
        self.assertFalse((path / 'inputmap.xml').exists())

    def test_own_profile_choice(self):
        docs = self.tmp / 'docs'
        for name, age in (('111', 50), ('222', 10), ('45850', 0), ('45841', 0), ('notes', 0), ('333', 100)):
            folder = docs / name
            folder.mkdir(parents=True)
            (folder / 'config.xml').write_text('<root/>', encoding='utf-8')
            stamp = time.time() - age
            os.utime(folder / 'config.xml', (stamp, stamp))
        (docs / '444').mkdir()                                                # no settings file
        self.assertEqual(ownsettings.own_profile([docs], user='').name, '222')   # newest, never ours
        self.assertEqual(ownsettings.own_profile([docs], user='333').name, '333')  # the Steam user's folder first
        self.assertEqual(ownsettings.own_profile([docs], user='999').name, '222')
        self.assertIsNone(ownsettings.own_profile([self.tmp / 'none'], user=''))
        with mock.patch.dict(os.environ, {'X4LS_OWN_PROFILE': str(docs / '111')}):
            self.assertEqual(ownsettings.own_profile([docs], user='333').name, '111')

    def test_inputmap_session_params_are_taken_out(self):
        with mock.patch.object(ownsettings, 'SESSION_PARAMS', frozenset({'deadzone'})):
            data = ownsettings.merge_inputmap(OWN_INPUTMAP.encode())
        root = ElementTree.fromstring(data)
        self.assertEqual([p.get('name') for p in root.find('config')], ['invert_steering_pitch', 'sensitivity_fp_mouse_yaw'])
        self.assertEqual(len(root.findall('action')), 1)
        with self.assertRaises(ValueError):
            ownsettings.merge_inputmap(b'<root/>')

    def test_steering_shape_params_stay_x4s_default(self):
        deadzone = '    <param name="deadzone" value="20"/>\n'
        text = OWN_INPUTMAP.replace(deadzone, deadzone + '    <param name="yaw_into_roll" value="2"/>\n'
                                    '    <param name="invert_mouse_yaw" value="true"/>\n'
                                    '    <param name="sensitivity_fp_yaw" value="1.8"/>\n'
                                    '    <param name="sensitivity_fp_pitch" value="0.6"/>\n')
        self.assertNotEqual(text, OWN_INPUTMAP)
        (self.own / 'inputmap.xml').write_text(text, encoding='utf-8')
        got = (self.prepare() / 'inputmap.xml').read_text(encoding='utf-8')
        self.assertEqual(got, OWN_INPUTMAP)      # those lines out, the rest byte for byte the player's
        self.assertEqual(ownsettings.SESSION_PARAMS,
                         {'yaw_into_roll', 'invert_mouse_yaw', 'invert_mouse_roll',
                          'sensitivity_fp_yaw', 'sensitivity_fp_pitch'})
        self.assertIn('invert_steering_pitch', got)              # yaw and pitch inversion come over

    def test_lobby_test_windows_import_nothing(self):
        self.assertEqual(lobby.own_settings(lobby.LobbyOptions()), profile.FIND_OWN)
        self.assertIsNone(lobby.own_settings(lobby.LobbyOptions(display=3)))
        with mock.patch.dict(os.environ, {'X4LS_OWN_PROFILE': str(self.own)}):
            self.assertEqual(lobby.own_settings(lobby.LobbyOptions(display=3)), profile.FIND_OWN)

    def test_test_own_profile_spec(self):
        self.assertIsNone(profile.test_own_profile(None, 1))
        self.assertEqual(profile.test_own_profile(r'C:\own', 2), r'C:\own')
        self.assertEqual(profile.test_own_profile(r'1=C:\a;2=C:\b', 2), r'C:\b')
        self.assertIsNone(profile.test_own_profile(r'1=C:\a', 2))


if __name__ == '__main__':
    unittest.main()


class PrivacyNoticeTests(OwnSettingsTest):
    """X4's privacy-policy notice (the 2 Dec 2026 hotfix): once per player in the multiplayer profile, then kept."""

    def setUp(self):
        super().setUp()
        from lockstep.launcher import game
        verified = mock.patch.dict(game.VERIFIED, {'X4': game.BUILDS[1]}, clear=True)   # the hotfix runs
        verified.start()
        self.addCleanup(verified.stop)

    def press_ok(self, path):
        """What X4's OK does: the flag leaves the config (and X4 writes its configversion)."""
        text = (path / 'config.xml').read_text(encoding='utf-8').replace('<privacypolicychanged>true</privacypolicychanged>', '')
        (path / 'config.xml').write_text(text.replace('</root>', '<configversion>5</configversion></root>'), encoding='utf-8')

    def stamp(self, path):
        return json.loads((path / ownsettings.STAMP).read_text(encoding='utf-8'))

    def test_shown_once_then_kept_acknowledged(self):
        first = self.prepare()
        self.assertEqual(values(first / 'config.xml').get('privacypolicychanged'), 'true')   # due: X4 shows it
        self.assertEqual(self.stamp(first)['privacy'], 'shown')
        self.assertNotIn('configversion', values(first / 'config.xml'))   # X4's upgrades stay as on every client
        second = self.prepare()                                         # started again without OK: due again
        self.assertEqual(values(second / 'config.xml').get('privacypolicychanged'), 'true')
        self.press_ok(second)
        third = self.prepare()
        self.assertNotIn('privacypolicychanged', values(third / 'config.xml'))
        # X4 upgrades a config without configversion at every start, and its last step sets the flag again: named now,
        # with the session value the upgrade gives a fresh profile (every player's the same, the upgrade run or not)
        self.assertEqual(values(third / 'config.xml').get('configversion'), '5')
        self.assertEqual(values(third / 'config.xml').get('effectdistance'), '0.50')   # X4's own (not the 0.30 of 0.25.1)
        self.assertEqual(self.stamp(third)['privacy'], 'acknowledged')
        self.assertIn('privacy notice acknowledged before', profile.last_note)
        fourth = self.prepare()                                         # and from then on
        self.assertNotIn('privacypolicychanged', values(fourth / 'config.xml'))
        self.assertEqual(values(fourth / 'config.xml').get('configversion'), '5')

    def test_the_own_x4s_acknowledgement_counts_its_open_notice_does_not(self):
        own = (self.own / 'config.xml').read_text(encoding='utf-8').replace('<configversion>4</configversion>', '')
        self.assertEqual(values(self.prepare() / 'config.xml').get('privacypolicychanged'), 'true')   # 9.00's own config: due
        profile.remove_tree(self.root / str(profile.PROFILES[0]))
        (self.own / 'config.xml').write_text(own.replace('</root>', '<configversion>5</configversion></root>'), encoding='utf-8')
        self.assertNotIn('privacypolicychanged', values(self.prepare() / 'config.xml'))
        profile.remove_tree(self.root / str(profile.PROFILES[0]))
        (self.own / 'config.xml').write_text(own.replace('</root>', '<configversion>5</configversion>'
                                                         '<privacypolicychanged>true</privacypolicychanged></root>'), encoding='utf-8')
        self.assertEqual(values(self.prepare() / 'config.xml').get('privacypolicychanged'), 'true')

    def test_an_older_build_has_no_notice(self):
        from lockstep.launcher import game
        with mock.patch.dict(game.VERIFIED, {'X4': game.BUILDS[0]}, clear=True):
            path = self.prepare()
        self.assertNotIn('privacypolicychanged', values(path / 'config.xml'))
        self.assertNotIn('configversion', values(path / 'config.xml'))   # 9.00: its upgrade runs as it always did

    def test_test_clients_get_no_flag(self):
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)    # a test client: no import, no flag
        self.assertNotIn('privacypolicychanged', values(path / 'config.xml'))


class StopShipInMenuTests(unittest.TestCase):
    def test_every_session_profile_keeps_ships_flying_in_menus(self):
        """0.24 report: X4's default (on) stopped the ship and its travel drive whenever a player opened the map. A new
        profile has it off; since 25 Dec a player may turn it over in a multiplayer game, their own X4's value stays home."""
        base = profile.config_xml(1280, 720)
        self.assertEqual(ElementTree.fromstring(base).findtext('stopshipinmenu'), 'false')
        self.assertFalse(ownsettings.enforced('stopshipinmenu'))
        x4 = b'<?xml version="1.0"?><root><stopshipinmenu>true</stopshipinmenu></root>'
        text, _own, _kept = ownsettings.merge_config(base, x4, player=True)
        self.assertEqual(ElementTree.fromstring(text).findtext('stopshipinmenu'), 'false')
        text, _tags = ownsettings.without_own_config(base, x4)                   # no own X4: the last multiplayer game's
        self.assertEqual(ElementTree.fromstring(text).findtext('stopshipinmenu'), 'true')


class StickyFullThrottleTests(unittest.TestCase):
    def test_a_players_sticky_full_throttle_does_not_come_over(self):
        """9 Dec sweep: X4 reads stickyfullthrottle in the step (PlayerController::vfunc33) for every slot's ship; a
        player's own value stays home, X4's default (off) on every client."""
        self.assertIn('stickyfullthrottle', ownsettings.SESSION_CONFIG)
        base = profile.config_xml(1280, 720)
        own = b'<?xml version="1.0"?><root><stickyfullthrottle>true</stickyfullthrottle><volumevoice>0.50</volumevoice></root>'
        text, _own, _kept = ownsettings.merge_config(base, own, player=True)
        root = ElementTree.fromstring(text)
        self.assertIsNone(root.find('stickyfullthrottle'))
        self.assertEqual(root.findtext('volumevoice'), '0.50')


class SpeakTargetNameTests(unittest.TestCase):
    def test_every_session_profile_reads_no_target_names(self):
        """9 Dec (rid split at 16095): X4 queues the target name line only on a PC that steers by mouse; the session's
        value is off on every client (X4's default is on), own settings or not."""
        root = ElementTree.fromstring(profile.config_xml(1280, 720))
        self.assertEqual(root.findtext('speaktargetname'), 'false')
        self.assertIn('speaktargetname', ownsettings.SESSION_CONFIG)
        self.assertEqual(ownsettings.FORCED['speaktargetname'], 'false')

    def test_a_player_with_it_on_gets_it_off(self):
        base = profile.config_xml(1280, 720)
        own = b'<?xml version="1.0"?><root><speaktargetname>true</speaktargetname><volumevoice>0.50</volumevoice></root>'
        text, _own, _kept = ownsettings.merge_config(base, own, player=True)
        root = ElementTree.fromstring(text)
        self.assertEqual(root.findtext('speaktargetname'), 'false')
        self.assertEqual(root.findtext('volumevoice'), '0.50')


OWN_LOADOUTS = b'''<?xml version="1.0" encoding="UTF-8"?>
<loadouts>
  <loadout id="player_1000" name="Own &amp; old" description="" macro="ship_test_s_a_macro" player="1">
    <macros>
      <engine macro="engine_test_mk1_macro" path="../con_engine_01"/>
    </macros>
  </loadout>
</loadouts>
'''

MP_LOADOUT = '''  <loadout id="player_2000" name="Made in multiplayer" description="" macro="ship_test_m_b_macro" player="1">
    <macros>
      <shield macro="shield_test_mk2_macro" path="../con_shield_01"/>
    </macros>
  </loadout>
'''


def loadout_ids(path):
    return [el.get('id') for el in ElementTree.parse(path).getroot()]


class SavedLoadoutsTests(unittest.TestCase):
    """11 Dec, 0.26.5.1 report "saved loadouts aren't working for player 2": X4 keeps the ship loadouts a player saves
    in loadouts.xml of the PROFILE (read at X4's start); the multiplayer profile had none and lost the ones saved in a
    game at every prepare (new session, resync, rejoin)."""
    setUp = OwnSettingsTest.setUp
    tearDown = OwnSettingsTest.tearDown
    prepare = OwnSettingsTest.prepare
    snapshot = OwnSettingsTest.snapshot

    def test_the_players_own_loadouts_come_over_unchanged_and_the_own_profile_is_only_read(self):
        (self.own / 'loadouts.xml').write_bytes(OWN_LOADOUTS)
        before = self.snapshot()
        path = self.prepare()
        self.assertEqual((path / 'loadouts.xml').read_bytes(), OWN_LOADOUTS)
        self.assertIn('loadouts.xml (1 from the own profile, 0 made in multiplayer)', profile.last_note)
        self.assertNotIn(str(self.tmp), profile.last_note)
        self.assertEqual(self.snapshot(), before)

    def test_a_loadout_saved_in_multiplayer_survives_the_next_prepare_beside_the_own_ones(self):
        (self.own / 'loadouts.xml').write_bytes(OWN_LOADOUTS)
        before = self.snapshot()
        path = self.prepare()
        # X4's SaveLoadout2 in the game: the whole file again, the own entry and the new one
        saved = OWN_LOADOUTS.replace(b'</loadouts>', MP_LOADOUT.encode() + b'</loadouts>')
        (path / 'loadouts.xml').write_bytes(saved)
        for _ in range(2):                                            # resync, then the next session
            path = self.prepare()
            self.assertEqual(loadout_ids(path / 'loadouts.xml'), ['player_1000', 'player_2000'])
        root = ElementTree.parse(path / 'loadouts.xml').getroot()
        self.assertEqual(root[0].get('name'), 'Own & old')
        self.assertEqual(root[1].find('macros/shield').get('macro'), 'shield_test_mk2_macro')
        self.assertIn('loadouts.xml (1 from the own profile, 1 made in multiplayer)', profile.last_note)
        self.assertEqual(self.snapshot(), before)                     # nothing written to the own profile

    def test_a_new_own_loadout_from_single_player_joins_at_the_next_start(self):
        path = self.prepare()
        (path / 'loadouts.xml').write_bytes(b'<?xml version="1.0" encoding="UTF-8"?>\n<loadouts>\n' + MP_LOADOUT.encode()
                                            + b'</loadouts>\n')
        (self.own / 'loadouts.xml').write_bytes(OWN_LOADOUTS)        # saved in single player since
        path = self.prepare()
        self.assertEqual(loadout_ids(path / 'loadouts.xml'), ['player_1000', 'player_2000'])

    def test_without_an_own_file_the_multiplayer_ones_stay(self):
        path = self.prepare()
        self.assertFalse((path / 'loadouts.xml').exists())
        data = b'<?xml version="1.0" encoding="UTF-8"?>\n<loadouts>\n' + MP_LOADOUT.encode() + b'</loadouts>\n'
        (path / 'loadouts.xml').write_bytes(data)
        self.assertEqual((self.prepare() / 'loadouts.xml').read_bytes(), data)
        with mock.patch.dict(os.environ, {'X4LS_OWN_SETTINGS': '0'}):  # the import off: still the player's profile
            self.assertEqual((self.prepare() / 'loadouts.xml').read_bytes(), data)

    def test_a_damaged_file_never_takes_the_other_with_it(self):
        (self.own / 'loadouts.xml').write_bytes(OWN_LOADOUTS)
        path = self.prepare()
        (path / 'loadouts.xml').write_bytes(b'<loadouts><loadout id="player_3"')   # cut off
        self.assertEqual((self.prepare() / 'loadouts.xml').read_bytes(), OWN_LOADOUTS)
        self.assertEqual(profile.merge_library(b'<loadouts', OWN_LOADOUTS)[0], OWN_LOADOUTS)
        self.assertEqual(profile.merge_library(OWN_LOADOUTS, b'<plans><plan id="x"/></plans>')[0], OWN_LOADOUTS)

    def test_a_closing_tag_on_the_last_entrys_line(self):
        own = b'<loadouts><loadout id="a"/></loadouts>'
        data, n_own, n_mp = profile.merge_library(own, b'<loadouts><loadout id="a"/><loadout id="b" name="x"/></loadouts>')
        self.assertEqual((n_own, n_mp), (1, 1))
        self.assertEqual([el.get('id') for el in ElementTree.fromstring(data)], ['a', 'b'])
        self.assertEqual(profile.merge_library(b'<loadouts/>', own)[0], own)

    def test_a_test_clients_profile_keeps_no_loadouts(self):
        path = profile.prepare(profile.PROFILES[0], ['x4_lan_lab'], 1280, 720, root=self.root)
        (path / 'loadouts.xml').write_bytes(OWN_LOADOUTS)
        path = profile.prepare(profile.PROFILES[0], ['x4_lan_lab'], 1280, 720, root=self.root)
        self.assertFalse((path / 'loadouts.xml').exists())


class StationPlans(unittest.TestCase):
    setUp = OwnSettingsTest.setUp
    tearDown = OwnSettingsTest.tearDown
    prepare = OwnSettingsTest.prepare
    name = 'constructionplans.xml'
    plans = (b'<plans><plan id="player_1" name="Pier &amp; storage">'
             b'<entry index="1" macro="test_pier_macro"/></plan></plans>\n')

    def test_keep_the_multiplayer_editor_file_across_resync_and_rejoin(self):
        path = self.prepare()
        (path / self.name).write_bytes(self.plans)
        (path / 'save' / 'old.xml.gz').write_bytes(b'old')
        self.assertEqual((self.prepare() / self.name).read_bytes(), self.plans)
        self.assertFalse((path / 'save' / 'old.xml.gz').exists())
        edited = self.plans.replace(b'Pier', b'Dock')
        (path / self.name).write_bytes(edited)
        with mock.patch.dict(os.environ, {'X4LS_OWN_SETTINGS': '0'}):
            self.assertEqual((self.prepare() / self.name).read_bytes(), edited)

    def test_no_import_no_resurrected_deletion_and_no_leak_to_another_player(self):
        (self.own / self.name).write_bytes(b'<plans><plan id="other"/></plans>')
        path = self.prepare()
        self.assertFalse((path / self.name).exists())
        (path / self.name).write_bytes(self.plans)
        other = profile.prepare(profile.PROFILES[1], ['x'], root=self.root, own=self.own)
        self.assertFalse((other / self.name).exists())
        self.assertEqual((self.prepare() / self.name).read_bytes(), self.plans)
        (path / self.name).unlink()
        self.assertFalse((self.prepare() / self.name).exists())
        self.assertEqual((self.own / self.name).read_bytes(), b'<plans><plan id="other"/></plans>')

    def test_unattended_lane_starts_clean(self):
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        (path / self.name).write_bytes(self.plans)
        profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        self.assertFalse((path / self.name).exists())


class WindowModeTests(unittest.TestCase):
    """15 Dec (a player's report: "it keeps going to a windowed screen instead of borderless, and any change I make to
    borderless reverts"): the window mode of a player's multiplayer X4, for each kind of own config.xml and for a player
    without one: the own choice comes over, a choice made in the multiplayer X4's options survives the next starts, and
    a player's X4 never gets the launcher's test window (windowed 1280x720). Synthetic profiles only."""

    WINDOW = ('fullscreen', 'borderless', 'res_width', 'res_height')

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.own = self.tmp / 'own' / '987654321'
        self.own.mkdir(parents=True)
        self.root = self.tmp / 'profiles'
        self.root.mkdir()
        env = mock.patch.dict(os.environ, {}, clear=False)
        env.start()
        self.addCleanup(env.stop)
        for key in ('X4LS_OWN_SETTINGS', 'X4LS_OWN_PROFILE'):
            os.environ.pop(key, None)

    def tearDown(self):
        profile.remove_tree(self.tmp)

    def own_config(self, body):
        (self.own / 'config.xml').write_text(f'<?xml version="1.0"?>\n<root>{body}<gamma>1.2</gamma></root>\n',
                                             encoding='utf-8')

    def prepare(self, own=None):
        return profile.prepare(profile.PROFILES[0], ['x'], 1280, 720, root=self.root, own=own or self.own)

    def window(self, path):
        got = values(path / 'config.xml')
        return tuple(got.get(key) for key in self.WINDOW)

    @staticmethod
    def pick_in_game(path, fullscreen, borderless, size=None):
        """What X4's options menu leaves when the player picks a window mode in the multiplayer X4: SaveFullscreenOption
        writes both elements (X4 9.00 0xfa9bb0), the resolution when one is picked."""
        items = [('fullscreen', fullscreen), ('borderless', borderless)]
        if size:
            items += [('res_width', str(size[0])), ('res_height', str(size[1]))]
        config = (path / 'config.xml').read_text(encoding='utf-8')
        (path / 'config.xml').write_text(profile.with_settings(config, items), encoding='utf-8')

    def test_each_own_window_comes_over(self):
        cases = (('<borderless>true</borderless>', (None, 'true', None, None)),
                 ('<fullscreen>false</fullscreen><borderless>true</borderless>', ('false', 'true', None, None)),
                 ('<fullscreen>true</fullscreen>', ('true', None, None, None)),
                 ('<fullscreen>true</fullscreen><borderless>false</borderless><res_width>2560</res_width>'
                  '<res_height>1440</res_height>', ('true', 'false', '2560', '1440')),
                 ('<fullscreen>false</fullscreen><borderless>false</borderless><res_width>1600</res_width>'
                  '<res_height>900</res_height>', ('false', 'false', '1600', '900')),
                 ('', (None, None, None, None)))                     # neither: X4's own default, never 1280x720
        for body, want in cases:
            with self.subTest(body=body):
                self.own_config(body)
                self.assertEqual(self.window(self.prepare()), want)

    def test_borderless_picked_in_game_survives_every_own_config(self):
        for body in ('', '<fullscreen>true</fullscreen>', '<fullscreen>true</fullscreen><borderless>false</borderless>',
                     '<fullscreen>false</fullscreen><borderless>false</borderless><res_width>1600</res_width>'
                     '<res_height>900</res_height>'):
            with self.subTest(body=body):
                profile.remove_tree(self.root)
                self.root.mkdir()
                self.own_config(body)
                path = self.prepare()
                self.pick_in_game(path, 'false', 'true')
                for _ in range(3):                                   # the next start, and the starts after it
                    path = self.prepare()
                    got = values(path / 'config.xml')
                    self.assertEqual((got['fullscreen'], got['borderless']), ('false', 'true'))
                    self.assertEqual(got['gamma'], '1.2')

    def test_a_single_player_change_of_the_window_wins_later(self):
        self.own_config('<fullscreen>true</fullscreen><borderless>false</borderless>')
        self.pick_in_game(self.prepare(), 'false', 'true')
        self.assertEqual(self.window(self.prepare())[:2], ('false', 'true'))
        self.own_config('<fullscreen>false</fullscreen><borderless>false</borderless>')   # windowed in single player
        self.assertEqual(self.window(self.prepare())[:2], ('false', 'false'))

    def test_no_own_profile_keeps_what_the_last_game_set(self):
        """No own profile found (a folder that is not there): until 15 Dec the test window at every start, and every
        option set in the game lost at the next."""
        missing = self.tmp / 'nowhere'
        path = self.prepare(missing)
        self.assertEqual(self.window(path), (None, None, None, None))
        self.assertIn('no own X4 profile found', profile.last_note)
        got = values(path / 'config.xml')
        self.assertEqual((got['autosave'], got['uisafemode'], got['stopshipinmenu'], got['orderqueue']),
                         ('false', 'false', 'false', 'keep'))
        self.pick_in_game(path, 'false', 'true', (1920, 1080))
        config = (path / 'config.xml').read_text(encoding='utf-8').replace(
            '</root>', '<gamma>1.3</gamma><autosave>true</autosave><effectdistance>0.3</effectdistance></root>')
        (path / 'config.xml').write_text(config, encoding='utf-8')
        (path / 'inputmap.xml').write_text(OWN_INPUTMAP.replace('</config>', '<param name="yaw_into_roll" value="1"/></config>'),
                                           encoding='utf-8')
        for _ in range(2):
            path = self.prepare(missing)
            got = values(path / 'config.xml')
            self.assertEqual(self.window(path), ('false', 'true', '1920', '1080'))
            self.assertEqual(got['gamma'], '1.3')
            self.assertEqual(got['autosave'], 'false')                  # the session's: forced
            self.assertNotIn('effectdistance', got)                     # the session's: never carried
            inputmap = (path / 'inputmap.xml').read_text(encoding='utf-8')
            self.assertIn('INPUT_KEYCODE_F9', inputmap)
            self.assertNotIn('yaw_into_roll', inputmap)                 # SESSION_PARAMS taken out
            self.assertIn('config.xml (', profile.last_note)
            self.assertNotIn(str(self.tmp), profile.last_note)
        self.own_config('<fullscreen>true</fullscreen>')                # an own profile found later: imported afresh
        self.assertEqual(self.window(self.prepare())[:2], ('true', None))

    def test_a_test_lanes_profile_is_not_carried_to_a_player(self):
        lane = profile.prepare(profile.PROFILES[0], ['x'], 960, 540, root=self.root)   # a test lane: own None
        self.assertEqual(self.window(lane), ('false', 'false', '960', '540'))          # the launcher's window, as before
        path = self.prepare(self.tmp / 'nowhere')
        self.assertEqual(self.window(path), (None, None, None, None))
        self.assertNotIn('kept from the last multiplayer game: config.xml (7', profile.last_note)

    def test_switched_off_keeps_the_launchers_window(self):
        with mock.patch.dict(os.environ, {'X4LS_OWN_SETTINGS': '0'}):
            path = self.prepare(self.tmp / 'nowhere')
        self.assertEqual(self.window(path), ('false', 'false', '1280', '720'))

    def test_an_unreadable_own_config_keeps_what_the_last_game_set(self):
        self.own_config('<fullscreen>true</fullscreen>')
        path = self.prepare()
        self.pick_in_game(path, 'false', 'true', (2560, 1440))
        (self.own / 'config.xml').write_text('<root><fullscreen>tr', encoding='utf-8')       # broken
        for _ in range(2):
            path = self.prepare()
            self.assertEqual(self.window(path), ('false', 'true', '2560', '1440'))
            self.assertIn('own config.xml not used', profile.last_note)
        real = ownsettings.read_limited

        def locked(p):
            if p.name == 'config.xml' and p.parent == self.own:
                raise PermissionError(13, 'Permission denied', str(p))
            return real(p)
        with mock.patch.object(ownsettings, 'read_limited', side_effect=locked):
            path = self.prepare()
        self.assertEqual(self.window(path), ('false', 'true', '2560', '1440'))
        self.assertIn('own config.xml not used (unreadable)', profile.last_note)
        self.assertNotIn(str(self.own), profile.last_note)                                 # no path in the log
        self.own_config('<fullscreen>false</fullscreen><borderless>false</borderless>')    # readable again: own wins
        self.assertEqual(self.window(self.prepare())[:2], ('false', 'false'))

    def test_a_players_window_is_never_moved_or_resized(self):
        from lockstep.launcher import session
        player = session.Options(clients=2, overlay=Path('o'), own_window=True)
        self.assertEqual({session.window_move(player, age, tiled) for age in (0, 21, 46, 3600) for tiled in (False, True)},
                         {None})
        self.assertIsNone(lobby.own_settings(mock.Mock(display=3, page_preview=None)))      # test windows: no import
        self.assertEqual(lobby.own_settings(mock.Mock(display=None, page_preview=None)), profile.FIND_OWN)

    def test_onedrive_profile_folder_is_said(self):
        root = self.tmp / 'OneDrive' / 'Documents' / 'Egosoft' / 'X4'
        root.mkdir(parents=True)
        self.own_config('')
        profile.prepare(profile.PROFILES[0], ['x'], root=root, own=self.own)
        self.assertIn('in a OneDrive folder', profile.last_note)
        profile.prepare(profile.PROFILES[0], ['x'], root=root)                             # a test lane: not said
        self.assertNotIn('OneDrive', profile.last_note)

    def test_lobby_modified_session_flight_options_never_leak_across_relaunch(self):
        """A player toggling Emergency Eject / Speak Target Name / Invert Mouse /
        Yaw Into Roll in the Lobby writes them into the multiplayer profile's config.xml and inputmap.xml; the
        next prepare() must strip every SESSION_CONFIG and SESSION_PARAMS entry, with or without an own profile."""
        self.own_config('<gamma>1.1</gamma><emergencyeject>false</emergencyeject>'
                        '<speaktargetname>true</speaktargetname>')
        (self.own / 'inputmap.xml').write_text(OWN_INPUTMAP, encoding='utf-8')
        path = self.prepare()
        # Simulate X4 writing Lobby Options changes into the multiplayer profile before exit.
        text = (path / 'config.xml').read_text(encoding='utf-8')
        text = text.replace('<speaktargetname>false</speaktargetname>', '<speaktargetname>true</speaktargetname>')
        text = text.replace('</root>', '<emergencyeject>false</emergencyeject>'
                            '<fpusecameraforward>true</fpusecameraforward><stickyfullthrottle>true</stickyfullthrottle></root>')
        (path / 'config.xml').write_text(text, encoding='utf-8')
        imap = (path / 'inputmap.xml').read_text(encoding='utf-8')
        imap = imap.replace('</config>', '<param name="invert_mouse_yaw" value="true"/>'
                            '<param name="invert_mouse_roll" value="false"/>'
                            '<param name="yaw_into_roll" value="2"/></config>')
        (path / 'inputmap.xml').write_text(imap, encoding='utf-8')
        # Relaunch with own profile: none of the session flight options leak, and held notes them.
        again = self.prepare()
        got = values(again / 'config.xml')
        self.assertEqual(got['speaktargetname'], 'false')
        for tag in ('emergencyeject', 'fpusecameraforward', 'stickyfullthrottle'):
            self.assertNotIn(tag, got, tag)
        for tag in ('emergencyeject', 'speaktargetname'):
            self.assertIn(tag, ownsettings.last_held)
        imap_out = (again / 'inputmap.xml').read_text(encoding='utf-8')
        for param in ('invert_mouse_yaw', 'invert_mouse_roll', 'yaw_into_roll'):
            self.assertNotIn(param, imap_out, param)
        # Also verify keep_without_own (no own profile found): still stripped and forced.
        missing = self.tmp / 'nowhere'
        (again / 'config.xml').write_text(
            (again / 'config.xml').read_text(encoding='utf-8').replace(
                '</root>', '<emergencyeject>false</emergencyeject></root>'),
            encoding='utf-8')
        no_own = self.prepare(missing)
        got2 = values(no_own / 'config.xml')
        self.assertEqual(got2['speaktargetname'], 'false')
        self.assertNotIn('emergencyeject', got2)
