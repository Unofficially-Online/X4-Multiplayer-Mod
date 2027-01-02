"""Every PC of a game plays with the host's simulation switches (src/lockstep/launcher/hostswitches.py): the list of
names is complete, a joiner's own other value loses with one log row, what a host sends is only data, and config.lua puts
the values into an X4 that runs already. No X4 runs here."""
import json
import os
import re
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import extension, hostswitches as switches, joinfiles, netjoin, netkit, session  # noqa: E402

try:
    from lupa.luajit21 import LuaError, LuaRuntime
except ImportError:   # pragma: no cover
    LuaError = LuaRuntime = None

# The relay and the modules of ours it reads switches in.
RELAY = ('native_gate_relay.py', 'native_gate_adaptive.py', 'native_gate_tick_rate.py')
QUOTED = re.compile(r'["\'](X4MP_[A-Z0-9_]+)["\'=]')


def names_in_source():
    """{X4MP_ name: a file that has it as a word in quotes}: the engine, the launcher, the Lua that X4 runs, and the relay,
    which the launcher starts with its own environment (host_list takes unsorted names out of that)."""
    found = {}
    for base, kinds in ((ROOT / 'src', ('.rs', '.c', '.h', '.py', '.lua')), (ROOT / 'tools', ('.lua', *RELAY))):
        for folder, folders, files in os.walk(base):
            folders[:] = [name for name in folders if name not in ('target', '.zig-cache', 'zig-out', '__pycache__')]
            for name in files:
                path = Path(folder) / name
                if (path.suffix in kinds or name in kinds) and name != 'hostswitches.py':
                    for match in QUOTED.finditer(path.read_text(encoding='utf-8', errors='replace')):
                        found.setdefault(match[1], str(path.relative_to(ROOT)))
    return found


class Sorting(unittest.TestCase):
    def test_every_switch_in_the_source_is_sorted(self):
        missing = {name: where for name, where in names_in_source().items()
                   if name not in switches.SIMULATION and name not in switches.OWN}
        self.assertEqual(missing, {}, 'sort these names in src/lockstep/launcher/hostswitches.py: SIMULATION (it can '
                         'change a result or its order; in doubt there) or OWN (a PC decides it for itself)')

    def test_the_scan_finds_switches_of_every_language(self):
        found = names_in_source()
        for name in ('X4MP_PIPE_FAR', 'X4MP_MOTION_INDEX', 'X4MP_RATE_120HZ', 'X4MP_PERMIT_PARTS'):   # Rust, C, Python, the relay
            self.assertIn(name, found)

    def test_the_relays_own_switches_stay_in_the_hosts_environment(self):
        own = {'X4MP_PERMIT_PARTS': '0', 'X4MP_RATE_FINE': '0'}
        env = dict(own)
        self.assertEqual(switches.host_list(environ=env), switches.DEFAULTS)
        self.assertEqual(env, own)

    def test_no_name_is_in_both_lists_and_every_pattern_compiles(self):
        self.assertEqual(set(switches.SIMULATION) & switches.OWN, set())
        for name, pattern in switches.SIMULATION.items():
            self.assertIsNotNone(re.compile(pattern), name)

    def test_every_rule_for_the_sector_owners_reaches_the_other_pcs(self):
        for value in ('all','all@600','far','far@900','near','near@600','494953:1@600','1:1,2:2'):
            self.assertTrue(switches.allowed('X4MP_SECTOR_OWNER', value), value)
        for value in ('fa','far@','far,1:1','nea','near@'):
            self.assertFalse(switches.allowed('X4MP_SECTOR_OWNER', value), value)

    def test_no_allowed_value_can_leave_its_place(self):
        """Not one simulation switch takes a path, a command or the end of a Lua string."""
        for name in switches.SIMULATION:
            for value in ('C:\\x', '../x', '/bin/sh', '1"', "1'", '1\n', '1;os.exit()', '$(x)', '%PATH%', '', '9' * 65, 1, None, True):
                self.assertFalse(switches.allowed(name, value), (name, value))


def no_defaults(case):
    """The way of the list alone: Defaults has the tests of what a game plays with by itself."""
    patch = mock.patch.dict(switches.DEFAULTS, clear=True)
    patch.start()
    case.addCleanup(patch.stop)


class Lists(unittest.TestCase):
    def setUp(self):
        no_defaults(self)
        self.rows = []
        self.env = {'PATH': 'kept'}
        self.addCleanup(self.clean)
        self.clean()

    def clean(self):
        switches._own.clear()
        switches._gone.clear()
        switches._listed = False

    def take(self, data):
        return switches.take(data, self.rows.append, self.env)

    def test_the_host_sends_what_it_has_set(self):
        self.env.update(X4MP_PIPE_FAR='2', X4MP_V3_SCRIPTS='0', X4MP_SPIKE_LOG='1')
        self.assertEqual(switches.host_list(self.rows.append, self.env), {'X4MP_PIPE_FAR': '2', 'X4MP_V3_SCRIPTS': '0'})
        self.assertEqual(self.env['X4MP_SPIKE_LOG'], '1')
        self.assertEqual(len(self.rows), 1)

    def test_a_bad_value_and_an_unsorted_name_count_for_nobody_the_host_neither(self):
        self.env.update(X4MP_PIPE_FAR='7', X4MP_NEW_PART='1')
        self.assertEqual(switches.host_list(self.rows.append, self.env), {})
        self.assertEqual(self.env, {'PATH': 'kept'})
        self.assertTrue(any('X4MP_PIPE_FAR' in row for row in self.rows))
        self.assertTrue(any('X4MP_NEW_PART' in row for row in self.rows))

    def test_a_joiners_other_value_loses_in_one_row(self):
        self.env.update(X4MP_V3_SCRIPTS='0', X4MP_PIPE_FAR='2', X4MP_HIT_THROUGH='1', X4MP_SPIKE_LOG='1')
        lost = self.take({'X4MP_V3_SCRIPTS': '2', 'X4MP_PIPE_FAR': '2'})
        self.assertEqual(lost, ['X4MP_HIT_THROUGH', 'X4MP_V3_SCRIPTS'])
        self.assertEqual(self.env, {'PATH': 'kept', 'X4MP_V3_SCRIPTS': '2', 'X4MP_PIPE_FAR': '2', 'X4MP_SPIKE_LOG': '1'})
        self.assertEqual(len(self.rows), 1)
        self.assertIn('X4MP_V3_SCRIPTS (here 0, host 2)', self.rows[0])
        self.assertIn('X4MP_HIT_THROUGH (here 1, host unset)', self.rows[0])

    def test_a_joiners_unsorted_name_counts_as_simulation(self):
        self.env['X4MP_NEW_PART'] = '1'
        self.assertEqual(self.take({}), ['X4MP_NEW_PART'])
        self.assertNotIn('X4MP_NEW_PART', self.env)
        self.assertIn('X4MP_NEW_PART=false', switches.config_lines(self.env))   # an X4 that runs already has it still

    def test_a_host_sends_only_known_names_and_allowed_values(self):
        self.take({'PATH': 'x', 'X4MP_GATE_SO': '/x', 'X4MP_SPIKE_FILE': 'x', 'X4MP_NEW_PART': '1', 'X4MP_PIPE_FAR': '2; x',
                   'X4MP_PIPE_PATH': 1, 'X4MP_FIGHT_MOVE': '0'})
        self.assertEqual(self.env, {'PATH': 'kept', 'X4MP_FIGHT_MOVE': '0'})
        self.assertEqual(len(self.rows), 2)
        self.assertIn('not taken', self.rows[0])

    def test_the_pass_beside_the_step_is_no_value_any_more(self):
        """X4MP_PIPE_PATH 2 and 3 are refused at the arm and end the session: nobody hosts or joins with them."""
        for value in ('2', '3'):
            self.assertFalse(switches.allowed('X4MP_PIPE_PATH', value))
        self.assertTrue(switches.allowed('X4MP_PIPE_PATH', '1'))

    def test_the_early_pass_is_one_value_or_its_two_forms_by_client(self):
        """The forms 1 and 2 of X4MP_PATH_EARLY, X4MP_TRAFFIC_EARLY and X4MP_ROUTES_BESIDE are the same simulation (the first has a 3, too), 0 is another: never side by side."""
        for name in ('X4MP_PATH_EARLY', 'X4MP_TRAFFIC_EARLY', 'X4MP_ROUTES_BESIDE'):
            for value in ('0', '1', '2', '1/2', '2/1/2'):
                self.assertTrue(switches.allowed(name, value))
            for value in ('4', '0/2', '1/0', '1/', ''):
                self.assertFalse(switches.allowed(name, value))
        self.assertTrue(switches.allowed('X4MP_PATH_EARLY', '3') and switches.allowed('X4MP_PATH_EARLY', '1/3'))
        self.assertFalse(switches.allowed('X4MP_TRAFFIC_EARLY', '3'))
        self.assertFalse(switches.allowed('X4MP_ROUTES_BESIDE', '3'))

    def test_a_long_or_strange_name_does_not_fill_the_log(self):
        self.take({'x' * 5000 + '\n' + str(k): '1' for k in range(50)})
        self.assertLess(len(self.rows[0]), 700)
        self.assertNotIn('\n', self.rows[0])

    def test_an_older_host_without_a_list_changes_nothing(self):
        self.env['X4MP_V3_SCRIPTS'] = '0'
        self.assertEqual(self.take(None), [])
        self.assertEqual(self.env['X4MP_V3_SCRIPTS'], '0')
        self.assertEqual(self.rows, [switches.NO_LIST])
        self.assertFalse(switches.listed())

    def test_what_is_no_list_changes_nothing(self):
        self.env['X4MP_V3_SCRIPTS'] = '0'
        self.take(['X4MP_V3_SCRIPTS'])
        self.assertEqual(self.env['X4MP_V3_SCRIPTS'], '0')
        self.assertEqual(len(self.rows), 1)

    def test_this_pcs_own_values_come_back_for_its_next_game(self):
        self.env.update(X4MP_V3_SCRIPTS='0', X4MP_NEW_PART='1')
        before = dict(self.env)
        self.take({'X4MP_V3_SCRIPTS': '2', 'X4MP_PIPE_FAR': '2'})
        self.take({'X4MP_V3_SCRIPTS': '1'})   # the next round of the same game: the host changed its mind
        self.assertEqual(self.env['X4MP_V3_SCRIPTS'], '1')
        self.assertNotIn('X4MP_PIPE_FAR', self.env)
        switches.release(self.env)
        self.assertEqual(self.env, before)

    def test_hosting_after_a_joined_game_sends_this_pcs_own(self):
        self.env['X4MP_V3_SCRIPTS'] = '0'
        self.take({'X4MP_V3_SCRIPTS': '2'})
        self.assertEqual(switches.host_list(self.rows.append, self.env), {'X4MP_V3_SCRIPTS': '0'})


class Defaults(unittest.TestCase):
    """What every game plays with when its host set nothing else: the host's X4 and every joiner's have the same."""
    PLACES = 'X4MP_PILOT_PLACES'
    SCRIPTS, RADAR = 'X4MP_V3_SCRIPTS', 'X4MP_V4_RADAR'

    def setUp(self):
        self.rows = []
        self.addCleanup(self.clean)
        self.clean()

    clean = Lists.clean

    def test_every_default_is_a_value_of_a_simulation_switch(self):
        for name, value in switches.DEFAULTS.items():
            self.assertTrue(switches.allowed(name, value), name)

    def test_the_told_places_are_set_right_on_every_pc(self):
        host, joiner = {}, {}
        sent = switches.host_list(self.rows.append, host)
        self.assertEqual(sent[self.PLACES], '2')
        self.assertEqual(switches.values(host), sent)   # the session record and the lobby's answer
        self.assertIn(self.PLACES + '="2"', switches.config_lines(host))   # the host's own X4
        self.assertEqual(host, {})
        self.assertEqual(switches.take(sent, self.rows.append, joiner), [])
        self.assertEqual(joiner, sent)
        self.assertIn(self.PLACES + '="2"', switches.config_lines(joiner))
        self.assertIn("This PC's own are the same", self.rows[-1])
        switches.release(joiner)
        self.assertEqual(joiner, {})

    def test_the_ships_move_on_every_core_on_every_pc(self):
        """Another simulation than with one thread (X4's own way, 0), so the host's list says it, stations and all."""
        names, joiner = {'X4MP_FIGHT_MOVE': '2', 'X4MP_FIGHT_MOVE_STATIONS': '1'}, {}
        sent = switches.host_list(self.rows.append, {})
        lines = [switches.config_lines({})]   # the host's own X4
        switches.take(sent, self.rows.append, joiner)
        lines.append(switches.config_lines(joiner))
        for name, value in names.items():
            self.assertEqual(sent[name], value)
            for line in lines:
                self.assertIn(f'{name}="{value}"', line)
        switches.release(joiner)
        self.assertEqual(switches.host_list(self.rows.append, {'X4MP_FIGHT_MOVE': '0'})['X4MP_FIGHT_MOVE'], '0')

    def test_no_script_is_put_off_on_any_pc(self):
        """It changes the world, so it is the host's: a player's own value loses and is named, the host's reaches all."""
        name, joiner = 'X4MP_AI_BUDGET', {'X4MP_AI_BUDGET': '160'}
        sent = switches.host_list(self.rows.append, {})
        self.assertEqual(sent[name], '0')
        self.assertIn(name + '="0"', switches.config_lines({}))
        self.assertEqual(switches.take(sent, self.rows.append, joiner), [name])
        self.assertIn(name + ' (here 160, host 0)', self.rows[-1])
        self.assertIn(name + '="0"', switches.config_lines(joiner))
        switches.release(joiner)
        self.assertEqual(joiner, {name: '160'})
        self.assertEqual(switches.host_list(self.rows.append, joiner)[name], '160')   # as a host it is this PC's to say

    def test_every_pc_draws_the_map_as_often_as_x4(self):
        """A picture is each PC's own: the host's list does not have it, every PC's own config.lua does."""
        name, joiner = 'X4MP_HOLO_MAP_STRIDE', {}
        sent = switches.host_list(self.rows.append, {name: '3'})
        self.assertNotIn(name, sent)
        self.assertIn(name + '="0"', switches.config_lines({}))
        switches.take(sent, self.rows.append, joiner)
        self.assertIn(name + '="0"', switches.config_lines(joiner))
        for mine, there in (('2', '2'), ('auto', 'auto'), ('', '0'), ('1"} x=1 --', '0')):
            self.assertIn(f'{name}="{there}"', switches.config_lines({name: mine}))
        self.assertTrue(set(switches.OWN_DEFAULTS) <= switches.OWN)

    def test_every_pc_searches_its_graphics_memory_four_places_at_a_time(self):
        """Each PC's own memory: the host's list does not have it, and a player may turn it off for this PC alone."""
        name = 'X4MP_HEAP_SEARCH'
        self.assertNotIn(name, switches.host_list(self.rows.append, {name: '0'}))
        for mine, there in (('', '2'), ('0', '0'), ('1', '1')):
            self.assertIn(f'{name}="{there}"', switches.config_lines({name: mine}))

    def test_every_pc_writes_its_saves_on_several_threads(self):
        """A save's packing is each PC's own; '-' is X4's own way, and a test may name several ways in turn."""
        name = 'X4MP_SAVE_LANES'
        self.assertNotIn(name, switches.host_list(self.rows.append, {name: '-'}))
        self.assertIn(name + '="sorq"', switches.config_lines({}))
        for mine, there in (('-', '-'), ('soc/sorq/-', 'soc/sorq/-'), ('s"', 'sorq'), ('s' * 41, 'sorq')):
            self.assertIn(f'{name}="{there}"', switches.config_lines({name: mine}))

    def test_every_pc_draws_its_pictures_in_one_place(self):
        """No early picture on a helper unless this PC's player asks for it, whatever the host has."""
        names, joiner = ('X4MP_PICTURE', 'X4MP_PICTURE_WINDOW'), {}
        sent = switches.host_list(self.rows.append, dict(zip(names, '45')))
        switches.take(sent, self.rows.append, joiner)
        for name in names:
            self.assertNotIn(name, sent)
            self.assertIn(name + '="0"', switches.config_lines(joiner))
        self.assertIn('X4MP_PICTURE="4"', switches.config_lines({'X4MP_PICTURE': '4'}))

    def test_every_pc_moves_its_menus_beside_the_picture(self):
        """The menus' helper is on unless this PC's player asks for X4's own thread, whatever the host has."""
        joiner = {}
        sent = switches.host_list(self.rows.append, {'X4MP_PIPE_HUD': '1'})
        switches.take(sent, self.rows.append, joiner)
        self.assertNotIn('X4MP_PIPE_HUD', sent)
        self.assertIn('X4MP_PIPE_HUD="4"', switches.config_lines(joiner))
        self.assertIn('X4MP_PIPE_HUD="1"', switches.config_lines({'X4MP_PIPE_HUD': '1'}))

    def test_the_scripts_run_beside_the_radar_with_shared_sectors_and_without(self):
        """Another simulation than with 0 (a script is told what the radar knew one step before), so the host's list says it."""
        for host, value in (({}, '2'), ({switches.LOADING: '0'}, '2'), ({'X4MP_SECTOR_OWNER': '0'}, '2'),
                            ({switches.LOADING: '0', self.RADAR: '0'}, '0'), ({self.RADAR: '0'}, '0')):
            with self.subTest(host=host):
                joiner = {self.RADAR: '0' if value == '2' else '2'}
                sent = switches.host_list(self.rows.append, dict(host))
                self.assertEqual((sent[self.SCRIPTS], sent[self.RADAR]), ('2', value))
                self.assertIn(f'{self.RADAR}="{value}"', switches.config_lines(dict(host)))   # the host's own X4
                switches.take(sent, self.rows.append, joiner)
                self.assertIn(f'{self.RADAR}="{value}"', switches.config_lines(joiner))
            self.clean()
        sent = switches.host_list(self.rows.append, {switches.LOADING: '0', self.SCRIPTS: '0'})   # not without the scripts' own
        self.assertNotIn(self.RADAR, sent)

    def test_a_hit_is_told_by_its_shots_touch_where_no_sector_is_shared(self):
        name = 'X4MP_HIT_NAMES'   # its short name counts touches that only an owner's PC sees
        self.assertEqual(switches.host_list(self.rows.append, {})[name], '0')
        self.assertNotIn(name, switches.host_list(self.rows.append, {switches.LOADING: '0'}))   # the library's own: on

    def test_over_an_old_relay_the_host_and_who_joined_play_with_the_same(self):
        host, joiner = {}, {}
        switches.take(json.loads(json.dumps(switches.host_list(self.rows.append, host))), self.rows.append, joiner)
        self.assertTrue(switches.share_none(joiner))
        joined = switches.config_lines(joiner)
        self.clean()
        self.assertTrue(switches.share_none(host))
        self.assertEqual(switches.config_lines(host), joined)
        self.assertIn(self.RADAR + '="2"', joined)

    # What this speed version turns on, each part by its own switch: (its name, on, X4's own way or the way before).
    PARTS = (('X4MP_V3_CUTS', '2', '0'), ('X4MP_V3_CUTS_PARTS', '15', '11'), ('X4MP_V3_PROBE', '2', '0'), ('X4MP_OWN_TRIM', '2', '0'),
             ('X4MP_V3_REGISTER', '2', '0'), ('X4MP_FIGHT_GUNS', '70', '6'), ('X4MP_FIGHT_MOVE', '2', '0'),
             ('X4MP_FIGHT_MOVE_STATIONS', '1', '0'), ('X4MP_V3_SCRIPTS', '2', '0'),
             ('X4MP_LANE_WAYS', '2', '0'), ('X4MP_REGIONS_DUE', '2', '0'), ('X4MP_PATH_TIDY', '2', '0'))

    def test_each_speed_part_is_on_and_the_host_alone_turns_it_off_for_everybody(self):
        for name, on, off in self.PARTS:
            for host, value in (({}, on), ({name: off}, off)):
                with self.subTest(part=name, value=value):
                    joiner = {name: on if value == off else off}   # a player's own other value loses
                    sent = switches.host_list(self.rows.append, dict(host))
                    self.assertEqual(sent[name], value)
                    switches.take(sent, self.rows.append, joiner)
                    self.assertIn(f'{name}="{value}"', switches.config_lines(joiner))
                self.clean()

    def test_the_speed_pack_is_on_and_the_host_alone_turns_a_part_off(self):
        for name, on in (('X4MP_SCRIPT_CUTS', '2'), ('X4MP_PIPE_VIEW', '2'), ('X4MP_SECTOR_WAIT', '1'), ('X4MP_ROUTES_BESIDE', '2'),
                         ('X4MP_V4_RADAR', '2')):
            for host, value in (({}, on), ({name: '0'}, '0')):
                with self.subTest(part=name, value=value):
                    joiner = {name: on if value == '0' else '0'}
                    sent = switches.host_list(self.rows.append, dict(host))
                    self.assertEqual(sent[name], value)
                    switches.take(sent, self.rows.append, joiner)
                    self.assertIn(f'{name}="{value}"', switches.config_lines(joiner))
                self.clean()

    def test_one_switch_of_the_host_takes_the_whole_speed_pack_back(self):
        for host, off in (({}, False), ({switches.PACK: '1'}, False), ({switches.PACK: '0'}, True)):
            with self.subTest(host=host):
                joiner = {'X4MP_SCRIPT_CUTS': '2'}
                sent = switches.host_list(self.rows.append, dict(host))
                switches.take(sent, self.rows.append, joiner)
                line = switches.config_lines(joiner)
                for name, value in {**switches.PACK_OFF, **switches.PACK_OWN}.items():
                    plays = value if off else {**switches.DEFAULTS, **switches.OWN_DEFAULTS}.get(name)
                    if plays is None:   # the library's own value
                        self.assertNotIn(f'{name}="', line)
                    else:
                        self.assertIn(f'{name}="{plays}"', line)
                self.assertEqual({name for name in switches.PACK_OFF if sent.get(name) == '0'},
                                 {name for name in switches.PACK_OFF if off or switches.DEFAULTS[name] == '0'})
            self.clean()
        sent = switches.host_list(self.rows.append, {switches.PACK: '0', 'X4MP_ROUTES_BESIDE': '2'})   # one part by itself
        self.assertEqual((sent['X4MP_ROUTES_BESIDE'], sent['X4MP_PIPE_VIEW']), ('2', '0'))
        self.clean()
        unshared = switches.host_list(self.rows.append, {switches.PACK: '0', switches.LOADING: '0'})
        self.assertEqual(unshared[self.RADAR], '2')   # without shared sectors the radar's part was on before the pack

    def test_the_host_alone_says_whether_places_are_kept(self):
        name = 'X4MP_PLACES_KEPT'
        for host, value in (({}, switches.DEFAULTS[name]), ({name: '0'}, '0'), ({name: '2'}, '2')):
            with self.subTest(value=value):
                joiner = {name: '1'}
                sent = switches.host_list(self.rows.append, dict(host))
                self.assertEqual(sent[name], value)
                switches.take(sent, self.rows.append, joiner)
                self.assertEqual(switches.config_lines(joiner).count(f'{name}='), 1)
                self.assertIn(f'{name}="{value}"', switches.config_lines(joiner))
            self.clean()

    def test_these_two_are_off_and_the_host_alone_turns_them_on_for_every_pc_of_its_game(self):
        for name, host, value in (('X4MP_HUD_ON_FOOT', {}, '0'), ('X4MP_HUD_ON_FOOT', {'X4MP_HUD_ON_FOOT': '1'}, '1'),
                                  ('X4MP_QUICK_PLACE', {}, '0'), ('X4MP_QUICK_PLACE', {'X4MP_QUICK_PLACE': '2'}, '2')):
            with self.subTest(part=name, value=value):
                joiner = {name: '0' if value != '0' else '1'}   # what a joiner has set by itself does not count
                sent = switches.host_list(self.rows.append, dict(host))
                self.assertEqual(sent[name], value)
                switches.take(sent, self.rows.append, joiner)
                self.assertIn(f'{name}="{value}"', switches.config_lines(joiner))
            self.clean()

    def test_a_part_with_wrong_answers_stays_off(self):
        self.assertNotIn('X4MP_V3_CARRY', switches.host_list(self.rows.append, {}))   # unset: off in the library

    def test_a_pcs_own_speed_parts_are_on_and_each_pc_turns_its_own_off(self):
        """The menus' still parts: what a player sets on his own PC counts there, whatever the host has."""
        text = (ROOT / 'src/native/rust/engine/perf/stations.rs').read_text(encoding='utf-8')
        library = dict(re.findall(r'\(c"(X4MP_\w+)", c"(\w+)"\)', re.search(r'(?s)const VALUES: .*?\];', text)[0]))
        for name, default, other, own in (('X4MP_V4_MENU', '2', '0', '2'),):   # own: the library's
            with self.subTest(part=name):
                self.assertEqual(library.get(name), own)
                sent = switches.host_list(self.rows.append, {name: other})
                self.assertNotIn(name, sent)
                self.assertIn(f'{name}="{default}"', switches.config_lines({}))
                self.assertIn(f'{name}="{other}"', switches.config_lines({name: other}))
                joiner = {name: other}
                switches.take(sent, self.rows.append, joiner)
                self.assertEqual(joiner[name], other)
            self.clean()

    def test_the_wake_of_a_job_thread_is_the_librarys_own_unless_a_player_sets_it(self):
        name = 'X4MP_JOB_WAKE'   # on under Wine and Proton alone (perf/job_wake): a row here would say one thing for every PC
        for own in ({}, {name: '0'}):   # a player's own value is in X4's environment, as for every switch without a row
            self.assertNotIn(name + '="', switches.config_lines(own))
        self.assertNotIn(name, switches.host_list(self.rows.append, {name: '1'}))

    def test_the_hosts_own_value_wins_on_every_pc(self):
        for value in '01':
            joiner = {}
            sent = switches.host_list(self.rows.append, {self.PLACES: value})
            self.assertEqual(sent[self.PLACES], value)
            switches.take(sent, self.rows.append, joiner)
            self.assertIn(f'{self.PLACES}="{value}"', switches.config_lines(joiner))
            self.clean()

    def test_a_value_the_switch_does_not_have_is_the_default(self):
        host = {self.PLACES: '7'}
        self.assertEqual(switches.host_list(self.rows.append, host)[self.PLACES], '2')
        self.assertEqual(host, {})

    # Wave 4's parts and the ship register: how a row of DEFAULTS turns each on and off (None: no row, the library's own
    # default), and what the library plays with when nobody set anything.
    ROWS = {
        'X4MP_FIGHT_GUNS': (None, '6', '70'),    # guns at rest
        'X4MP_V4_RADAR': ('2', None, None),      # radar one step later
        'X4MP_V3_SCRIPTS': ('2', None, None),    # AI scripts beside the pass
        'X4MP_V3_EVENTS': ('2', None, None),     # due events counted and cut
        'X4MP_V3_CONTACTS': ('1', None, None),   # more questions about radar contacts answered there
        'X4MP_V3_EVENTS_AHEAD': ('1', None, None),   # the next due events' objects into the cache (off until measured)
        'X4MP_V3_REGISTER': ('2', None, None),   # far ships only when due
        'X4MP_SECTOR_OWNER': ('near@600', None, None),   # sector sharing
        'X4MP_SECTOR_LACKS': ('1', None, None),  # what a PC lacks of a turn it says
        'X4MP_SECTOR_LESS': ('46', None, None),  # the owners' own work the shorter way
        'X4MP_SECTOR_HELPERS': ('3', None, None),   # an owned sector's ships on helper threads
    }

    def test_each_part_is_turned_on_and_off_by_the_launcher_alone_and_the_same_on_every_pc(self):
        text = (ROOT / 'src/native/rust/engine/perf/stations.rs').read_text(encoding='utf-8')
        library = dict(re.findall(r'\(c"(X4MP_\w+)", c"(\w+)"\)', re.search(r'(?s)const VALUES: .*?\];', text)[0]))
        for name, (on, off, own) in self.ROWS.items():
            self.assertEqual(library.get(name), own, name)
            for row in (on, off):
                rows = {other: value for other, value in switches.DEFAULTS.items() if other != name}
                rows.update({name: row} if row is not None else {})
                word = f'{name}="{row}"' if row is not None else f'{name}=false'   # false: the library's own default
                host, joiner = {}, {name: 'another value'}
                with self.subTest(part=name, row=row), mock.patch.object(switches, 'DEFAULTS', rows):
                    sent = json.loads(json.dumps(switches.host_list(self.rows.append, host)))
                    self.assertEqual(sent.get(name), row)
                    self.assertRegex(switches.config_lines(host), rf'[{{,]{re.escape(word)}[,}}]')
                    switches.take(sent, self.rows.append, joiner)
                    self.assertRegex(switches.config_lines(joiner), rf'[{{,]{re.escape(word)}[,}}]')
                    self.assertEqual(joiner.get(name), row)
                self.clean()

    def test_the_radars_default_goes_with_the_scripts_default(self):
        self.assertEqual(switches.DEFAULTS[self.RADAR], '2')
        both = dict(switches.DEFAULTS)
        for rows, env in (({name: value for name, value in both.items() if name != self.SCRIPTS}, {}),
                          (both, {self.SCRIPTS: '0'})):
            with mock.patch.object(switches, 'DEFAULTS', rows):
                sent = switches.host_list(self.rows.append, env)
                self.assertNotIn(self.RADAR, sent)
                self.assertIn(self.RADAR + '=false', switches.config_lines(env))
            self.clean()
        self.assertEqual(switches.host_list(self.rows.append, {self.SCRIPTS: '0', self.RADAR: '2'})[self.RADAR], '2')   # asked for

    def test_the_sectors_are_shared_out_with_the_pages_loading_and_the_same_on_every_pc(self):
        self.assertTrue(switches.SHARING <= set(switches.DEFAULTS))
        joiner = {}
        sent = switches.host_list(self.rows.append, {})
        self.assertEqual({name: sent.get(name) for name in switches.SHARING},
                         {name: switches.DEFAULTS[name] for name in switches.SHARING})
        switches.take(sent, self.rows.append, joiner)
        self.assertIn('X4MP_SECTOR_OWNER="near@600"', switches.config_lines(joiner))
        self.clean()
        for host in ({switches.LOADING: '0'}, {'X4MP_SECTOR_OWNER': '0'}):   # the page's switch, and the host's own word
            joiner = {'X4MP_SECTOR_OWNER': 'near@600'}
            with self.subTest(host=host):
                sent = switches.host_list(self.rows.append, dict(host))
                self.assertEqual({name: sent[name] for name in switches.SHARING if name in sent},
                                 {**switches.UNSHARED, **{name: value for name, value in host.items() if name in switches.SHARING}})
                switches.take(sent, self.rows.append, joiner)
                self.assertNotIn('near@600', switches.config_lines(joiner))
                self.assertIn('X4MP_OWN_SNAP_WALK=false', switches.config_lines(joiner))
            self.clean()
        by_hand = switches.host_list(self.rows.append, {switches.LOADING: '0', 'X4MP_SECTOR_OWNER': 'far@900'})
        self.assertEqual((by_hand['X4MP_SECTOR_OWNER'], by_hand['X4MP_SECTOR_PARTS']), ('far@900', '128'))

    def test_a_joiner_plays_without_it_when_the_host_does(self):
        """A host whose list has no such name plays with the library's default: this PC's own must not differ."""
        for own in ({}, {self.PLACES: '2'}):
            switches.take({}, self.rows.append, own)
            self.assertNotIn(self.PLACES, switches.values(own))
            self.assertIn(self.PLACES + '=false', switches.config_lines(own))
            self.clean()


class Launcher(unittest.TestCase):
    """The ways of the list through the launcher, with this process's environment."""

    def setUp(self):
        no_defaults(self)
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.dir = Path(self.temp.name)
        clean = {name: value for name, value in os.environ.items() if name not in switches.SIMULATION}
        patch = mock.patch.dict(os.environ, clean, clear=True)
        patch.start()
        self.addCleanup(patch.stop)
        self.addCleanup(switches.release)   # before the environment is put back
        switches.release()
        self.rows = []

    def host_files(self, recipe=None):
        save = self.dir / 'save.xml.gz'
        save.write_bytes(b'save')
        return types.SimpleNamespace(recipe=dict(recipe or {}), players=2, sha256='ab' * 32, snapshot=save)

    def sent(self, recipe=None):
        paths = netkit.upload_files(self.host_files(recipe), self.dir / 'upload', log=self.rows.append)
        return json.loads(Path(paths[netkit.RECIPE]).read_text(encoding='utf-8'))

    def test_the_hosts_recipe_has_the_list(self):
        os.environ['X4MP_PIPE_FAR'] = '2'
        self.assertEqual(self.sent()['switches'], {'X4MP_PIPE_FAR': '2'})

    def test_a_continued_save_sends_the_list_of_now(self):
        os.environ['X4MP_PIPE_FAR'] = '1'
        self.assertEqual(self.sent({'switches': {'X4MP_PIPE_FAR': '2', 'X4MP_FIGHT_MOVE': '3'}})['switches'],
                         {'X4MP_PIPE_FAR': '1'})

    def joiner(self, **own):
        job = types.SimpleNamespace(flow=types.SimpleNamespace(log=self.rows.append), show=lambda *a, **k: None,
                                    config=types.SimpleNamespace(kit=types.SimpleNamespace(gate_dll=self.dir / 'dll')),
                                    check_dlcs=lambda save, recipe=None: None, check_mods=lambda recipe, save: None, progress=None)
        (self.dir / 'dll').write_bytes(b'MZ')
        os.environ.update(own)
        return job

    def test_a_joiner_has_the_hosts_values_before_its_session_is_built(self):
        job = self.joiner(X4MP_V3_SCRIPTS='0')
        seen = []
        with mock.patch.object(netkit, 'check_session_files', return_value={'switches': {'X4MP_V3_SCRIPTS': '2'}}), \
                mock.patch.object(netkit, 'joined_session',
                                  side_effect=lambda *a, **k: seen.append(os.environ['X4MP_V3_SCRIPTS'])):
            netjoin.JoinJob.checked_session(job, self.dir, None)
        self.assertEqual(seen, ['2'])
        self.assertTrue(any('here 0, host 2' in row for row in self.rows))

    def test_a_recipe_whose_switches_are_no_table_is_refused(self):
        recipe = {'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2, 'mode': 'coop', 'minutes': 40, 'set': [], 'open': [],
                  'join_mode': 'report', 'lua_block': '', 'full_logs': False, 'gate_dll_sha': 'a' * 64, 'snapshot_sha': 'b' * 64}
        for good in ({}, {'switches': None}, {'switches': {'X4MP_PIPE_FAR': '2'}}):
            netkit.validate_recipe({**recipe, **good})
        with self.assertRaisesRegex(netkit.KitError, 'switches'):
            netkit.validate_recipe({**recipe, 'switches': 'X4MP_PIPE_FAR=2'})

    def test_the_session_record_has_the_list_only_when_given(self):
        path = joinfiles.write_session(self.dir / 'a.json', 6, 2, 30, switches={'X4MP_PIPE_FAR': '2'})
        self.assertEqual(json.loads(Path(path).read_text(encoding='utf-8'))['switches'], {'X4MP_PIPE_FAR': '2'})
        path = joinfiles.write_session(self.dir / 'b.json', 6, 2, 30)
        self.assertNotIn('switches', json.loads(Path(path).read_text(encoding='utf-8')))

    def test_another_launchers_config_has_the_list(self):
        os.environ['X4MP_PIPE_FAR'] = '2'
        self.assertIn('X4MP_PIPE_FAR="2"', session.remote_config('192.0.2.1', 47000, 'ab' * 16, 2, 2, 1)['config'])

    def config(self):
        (self.dir / 'ui').mkdir(exist_ok=True)
        (self.dir / 'ui' / 'config.lua.append').write_text('X4LAN_CONFIG.slot = "@X4LANE_SLOT@"\n', encoding='utf-8')
        return extension.config_text(self.dir, 2, 47000, 'ab' * 16, 2)

    def x4(self, answers='nil'):
        """X4's Lua state as it is (its require: ffi.C refuses every function that is not X4's own, ffi.load is gone; seen
        in every game of 24 Dec), and a gate library with host_switch. `env` is the environment of the process."""
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          logs,env={},{X4MP_V3_SCRIPTS='0',X4MP_PIPE_FAR='1',PATH='kept'}
          DebugError=function(text) logs[#logs+1]=text end
          package.loaded.ffi={os='Windows',cdef=function() end,C=setmetatable({},{__index=function(_,name)
            error("Access to FFI function '"..name.."' is restricted!") end})}
          gate={host_switch=function(name,value)   -- the names that perf/stations.rs takes
            if not name:match('^X4MP_[%w_]+$') and not name:match('^X4LS_[%w_]+$') then return -1 end
            local answer=(''' + answers + ''')
            if answer then return answer end
            local same=env[name]==value; env[name]=value; return same and 0 or 1
          end}
        ''')
        return lua

    def probe_part(self):
        """The probe's own lines, as X4 runs them after the gate library is loaded."""
        text = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
        begin, end = "-- The host's simulation switches (config.lua's", '\n-- A second session in the same X4 (native_gate_again = '
        self.assertEqual(text.count(begin), 1)
        at = text.index(begin)
        # after the library is there, before a copy of it is taken and before anything else is asked of it
        self.assertLess(text.index("local gate=(function()"), at)
        self.assertNotRegex(re.sub(r'(?s)^.*?\nend\)\(\)\n', '', text[text.index("local gate=(function()"):at]), r'gate\.')
        self.assertLess(at, text.index('gate.spent'))
        return 'local cfg=X4LAN_CONFIG\n' + text[at:text.index(end, at)]

    @unittest.skipIf(LuaRuntime is None, 'lupa is not installed')
    def test_an_x4_that_runs_already_gets_the_hosts_values(self):
        os.environ['X4MP_PIPE_FAR'] = '2'
        lua = self.x4()
        lua.execute(self.config())
        self.assertEqual(list(lua.globals().logs.values()), [], 'config.lua carries the list and calls nothing')
        lua.execute(self.probe_part())
        every = lua.eval('(function() local n=0 for _ in pairs(X4LAN_CONFIG.host_switches) do n=n+1 end return n end)()')
        self.assertEqual(dict(lua.globals().env), {'X4MP_PIPE_FAR': '2', 'PATH': 'kept', **switches.OWN_DEFAULTS})
        self.assertEqual(list(lua.globals().logs.values()), [
            f'[X4LAN] NATIVE_GATE HOST_SWITCHES applied={every} changed=11 '
            'X4MP_HEAP_SEARCH=2 X4MP_HOLO_MAP_STRIDE=0 X4MP_NAMES_KEPT=2 X4MP_PARTICLES_BESIDE=2 X4MP_PICTURE=0 X4MP_PICTURE_WINDOW=0 X4MP_PIPE_FAR=2 X4MP_PIPE_HUD=4 '
            'X4MP_SAVE_LANES=sorq X4MP_V3_SCRIPTS=unset X4MP_V4_MENU=2'])
        self.assertGreater(every, 70)
        lua.execute(self.probe_part())   # the UI's reload in the same game
        self.assertTrue(lua.globals().logs[2].endswith(' changed=0'), lua.globals().logs[2])

    @unittest.skipIf(LuaRuntime is None, 'lupa is not installed')
    def test_a_pc_that_cannot_take_them_does_not_start(self):
        for answer, gate in (('-1', None), ('nil', 'gate.host_switch=nil')):
            lua = self.x4(answer)
            lua.execute(self.config() + (gate or ''))
            with self.assertRaisesRegex(LuaError, "the host's switch X4(MP|LS)_\\w+ could not be set here"):
                lua.execute(self.probe_part())

    def test_an_unsorted_name_is_off_there_too_and_only_a_word_is_written(self):
        os.environ['X4MP_NOBODY_KNOWS'] = '1'
        os.environ['X4MP_ODD-NAME'] = '1'
        try:
            switches.host_list()
            text = switches.config_lines()
        finally:
            os.environ.pop('X4MP_NOBODY_KNOWS', None)
            os.environ.pop('X4MP_ODD-NAME', None)
        self.assertIn('X4MP_NOBODY_KNOWS=false', text)
        self.assertNotIn('ODD', text)
        self.assertEqual(text.count('\n'), 1)

    def test_the_library_takes_every_name_and_value(self):
        """perf/stations.rs refuses a name with another beginning, and one refusal keeps the PC out of the game."""
        text = (ROOT / 'src/native/rust/engine/perf/stations.rs').read_text(encoding='utf-8')
        prefixes = re.findall(r'b"(\w+)"', re.search(r'const PREFIXES: .*? = (.*);', text)[1])
        longest = int(re.search(r'const TEXT: usize = (\d+);', text)[1])
        for name in switches.SIMULATION:
            self.assertRegex(name, rf'^(?:{"|".join(prefixes)})[A-Za-z0-9_]+$')
            self.assertLess(len(name), longest)

    def test_both_gates_have_the_function(self):
        for gate in ('core/gate.c', 'linux/gate_linux.c'):
            text = (ROOT / 'src' / 'native' / 'engine' / gate).read_text(encoding='utf-8')
            self.assertRegex(text, r'x4station_lua_host_switch, 0\);\s+p_lua_setfield\(L, -2, "host_switch"\);')


if __name__ == '__main__':
    unittest.main()
