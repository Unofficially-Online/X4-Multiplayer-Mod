"""Every player's own guild offers (native_gate_guilds_per_player): tools/dev/native_gate_guilds.xml, native_gate_guild_offers.xml and
native_gate_guild_threads.xml. Read only: the files' form, how they ship and are switched, and with X4LAN_GAMEDATA (the unpacked game
data of X4 9.00) that both patches apply to X4's scripts and find there what they lean on. Not evidence of the game's own offers."""
import os
import re
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
SCRIPT, OFFERS, THREADS = (DEV / f'native_gate_{n}.xml' for n in ('guilds', 'guild_offers', 'guild_threads'))
STOCK = tuple(f'md/x4ep1_{n}_subscriptions.xml' for n in ('war', 'trade', 'pirates'))
START = "/mdscript/cues/cue[@name='Start']/cues/cue"
ON = '@global.$X4LAN_GuildsOwn and global.$X4LAN_Players?'
KEY = 'native_gate_guilds_per_player'


def library(name):
    return next(e for e in ET.parse(SCRIPT).getroot().iter('library') if e.get('name') == name)


class FormTests(unittest.TestCase):
    def test_the_files_ship_and_one_patch_serves_the_three_guild_scripts(self):
        self.assertIn('md/' + SCRIPT.name, defaults.MD_FILES)
        for stock in STOCK:
            self.assertEqual(defaults.MD_PATCHES[stock], OFFERS.name)
        self.assertEqual(defaults.MD_PATCHES['md/mc_management.xml'], THREADS.name)

    def test_the_patches_places(self):
        diff = ET.parse(OFFERS).getroot()
        self.assertEqual([(e.tag, e.get('sel'), e.get('pos')) for e in diff], [
            ('add', START + "[@name='CalculateThreads']/conditions", None),
            ('add', START + "[@name='CalculateThreads']/actions", 'prepend'),
            ('add', START + "[@name='CalculateThreads']/actions", None),
            ('add', START + "[@name='Register_Thread']/actions", None),
            ('add', START + "[@name='Thread_Accepted']/actions", 'prepend'),
            ('add', START + "[@name='Thread_Accepted']/actions", None)])
        # without the session's word nothing of ours is done: the lists are swapped behind it, and put back only when they were
        self.assertEqual(diff[0][0].get('value'), "not @global.$X4LAN_GuildsOwn or not global.$X4LAN_Players? or @event.param == 'x4lan_own'")
        for i in (1, 3, 4):
            self.assertEqual([(e.tag, e.get('value')) for e in diff[i]], [('do_if', ON)])
        for i in (2, 5):
            self.assertEqual([e.get('ref') for e in diff[i]], ['md.X4LAN_Guilds.X4LAN_GuildAll'])
        self.assertEqual([e.get('value') for e in library('X4LAN_GuildAll').find('actions')], ['$X4LAN_Active?', '$X4LAN_Others?'])
        threads = ET.parse(THREADS).getroot()
        self.assertEqual(len(threads), 1)
        self.assertTrue(threads[0][0].get('value').startswith(ON + ' and @$Failed and not @$Interrupted and Thread_Manager_Accepted.state == cuestate.complete'))

    def test_every_library_the_patches_call_is_there(self):
        there = {e.get('name') for e in ET.parse(SCRIPT).getroot().iter('library')}
        called = {ref for f in (OFFERS, THREADS) for ref in re.findall(r'ref="md\.X4LAN_Guilds\.(\w+)"', f.read_text(encoding='utf-8'))}
        self.assertEqual(called, {'X4LAN_GuildMe', 'X4LAN_GuildOwnThreads', 'X4LAN_GuildOwnActive', 'X4LAN_GuildAll'})
        self.assertLessEqual(called, there)

    def test_every_player_is_asked_for_in_their_own_relay(self):
        calls = [(e.get('cue'), e.get('param')) for e in library('X4LAN_GuildRound').iter('signal_cue_instantly')]
        self.assertEqual(calls, [(f'md.X4LAN_SlotP{k}.Relay', '$Ask') for k in range(1, 9)])
        self.assertEqual(tuple(range(1, 9)), defaults.SLOT_RELAYS)
        asked = next(e for e in library('X4LAN_GuildRound').iter('do_for_each')).get('in')
        self.assertEqual(asked, '[' + ', '.join(f'md.X4Ep1_{n}_Subscriptions.CalculateThreads' for n in ('War', 'Trade', 'Pirates')) + ']')

    def test_the_switch(self):
        self.assertIn(KEY, defaults.ON_KEYS)
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn(f'guilds=cfg.native_gate_missions_per_player==true and cfg.{KEY}==true,', probe)
        core = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        word = "pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Guilds',g.guilds and 'on' or 'off')"
        self.assertEqual(core.count(word), 1)
        self.assertLess(core.index(word), core.index("'X4LAN_PlayerGroups','Players',list"))
        on = next(e for e in ET.parse(SCRIPT).getroot().iter('cue') if e.get('name') == 'Switch')
        self.assertEqual(on.find('conditions/event_ui_triggered').get('control'), "'Guilds'")
        self.assertIn("event.param3 == 'on'", on.find('actions/do_if').get('value'))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class StockTests(unittest.TestCase):
    def test_the_offers_patch_applies_to_each_guild_script(self):
        for stock in STOCK:
            with self.subTest(stock):
                root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
                start = next(c for c in root.find('cues') if c.get('name') == 'Start')
                cues = {c.get('name'): c for c in start.find('cues')}
                was = {n: [e.tag for e in cues[n].find('actions')] for n in ('CalculateThreads', 'Register_Thread', 'Thread_Accepted')}
                gamestarts.apply_diff(root, ET.parse(OFFERS).getroot(), OFFERS.name)
                now = {n: [e.tag for e in cues[n].find('actions')] for n in was}
                self.assertEqual(now['CalculateThreads'], ['do_if'] + was['CalculateThreads'] + ['include_actions'])
                self.assertEqual(now['Thread_Accepted'], ['do_if'] + was['Thread_Accepted'] + ['include_actions'])
                self.assertEqual(now['Register_Thread'], was['Register_Thread'] + ['do_if'])
                # X4 asks of a running mission only which guild's it is: a pause can stand in its place
                loops = [e for e in cues['CalculateThreads'].iter('do_for_each') if e.get('in') == '$ActiveThreads']
                self.assertTrue(loops)
                for loop in loops:
                    self.assertEqual(loop[0].get('value'), '$CurrentlyActiveThread.$Definition.$MissionGroup == $Potential_Thread.$MissionGroup')

    def test_every_guild_waits_five_minutes_and_not_behind_an_interrupted_mission(self):
        files = [Path(GAMEDATA) / 'base' / s for s in STOCK]
        files += [p for p in Path(GAMEDATA).glob('ego_dlc_*/md/x4ep1_*.xml') if 'Thread_Finished' in p.read_text(encoding='utf-8')]
        guilds = 0
        for path in files:
            root = ET.parse(path).getroot()
            for cue in root.iter('cue'):
                if (cue.get('name') or '').endswith('_Thread_Finished'):
                    guilds += 1
                    self.assertIn('not event.param.$interrupted', [e.get('value') for e in cue.iter('do_if')], cue.get('name'))
                if (cue.get('name') or '').endswith('_Set_Subscription_Status'):
                    self.assertEqual([e.get('exact') for e in cue.iter('set_value') if e.get('name') == '$CooldownTime'], ['player.age + 5min'])
        self.assertEqual(guilds, 11)

    def test_the_threads_patch_applies_before_the_guild_is_told(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/mc_management.xml').getroot()
        gamestarts.apply_diff(root, ET.parse(THREADS).getroot(), THREADS.name)
        clean = next(c for c in root.iter('cue') if c.get('name') == 'Thread_Manager_Cleanup').find('actions')
        at = [i for i, e in enumerate(clean) if e.get('value') == '@$ThreadManagerParams.$CleanupThreadCue']
        self.assertEqual(len(at), 1)
        self.assertTrue(clean[at[0] - 1].get('value').startswith(ON))
        self.assertIn('$interrupted = @$Interrupted', clean[at[0]][0].get('param'))


if __name__ == '__main__':
    unittest.main()
