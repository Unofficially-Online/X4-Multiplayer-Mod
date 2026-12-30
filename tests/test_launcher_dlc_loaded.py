"""A DLC pack whose folder is on the disk and that X4 does not run with (29 Dec: seven folders on both PCs, one X4 ran with five
of them; the join's check saw seven and seven, X4 refused the host's save in its load, and nobody was told for 290 s).
X4's own word counts now: its rows at its start, the page's question (HASDLC), and its refusal of a save in the load.
Synthetic folders, rows and clocks: no X4 runs here."""
import os
from pathlib import Path
import socket
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for folder in (ROOT / 'src', ROOT / 'tests'):
    if str(folder) not in sys.path:
        sys.path.insert(0, str(folder))

import netplay_fakes as fakes  # noqa: E402
import test_native_gate_lobby_views as views  # noqa: E402
from lockstep.launcher import (dlcs, game, loadguard, loadview, lobby, nethost, netjoin, netlobby, netplay,  # noqa: E402
                               progress, progresswin, session, shop)
from test_continue_dlc_mismatch import FIVE_DLCS, SEVEN_DLCS, make_fake_install, make_save_bytes  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402

MINI = ('ego_dlc_mini_01', 'ego_dlc_mini_02')
FIVE_HERE = 'HASDLC|boron,pirate,split,terran,timelines'
SEVEN_HERE = 'HASDLC|boron,mini_01,mini_02,pirate,split,terran,timelines'
# X4's own rows, word for word
STARTED = 'Logfile started, time Tue Dec 29 23:35:00 2026\n'
NOT_OWNED = ("[Init   ] 0.00 DLC 'X4: Hyperion Pack' is not owned, ignoring installed Egosoft extension 'ego_dlc_mini_01'\n"
             "[Init   ] 0.00 DLC 'X4: Envoy Pack' is not owned, ignoring installed Egosoft extension 'ego_dlc_mini_02'\n")
FIRST = "[Init   ] 0.00 Loading saved game 'save_009', first pass"
SECOND = "[Init   ] 9.70 Loading saved game 'save_009', second pass"
REFUSED = ('[=ERROR=] 0.00 GameClass::Load():',
           "Savegame requires extension 'ego_dlc_mini_02' version 900 or greater in the game folder but no version is available.",
           "Savegame requires extension 'ego_dlc_mini_01' version 900 or greater in the game folder but no version is available.")
MENU = '[Init   ] 0.00 Entering startmenu'
THERE = 'X4 there runs without Hyperion Pack, Envoy Pack'


def backend_of(root):
    """The lobby's own backend over a PC with all seven folders, its X4 given all of them."""
    page = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
    page.install = page.view = make_fake_install(root, SEVEN_DLCS)
    page.log = lambda text: None
    backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
    backend.game = page
    return backend


class Words(unittest.TestCase):
    def test_what_the_page_may_say(self):
        self.assertEqual(dlcs.said('boron,mini_01-'), (('ego_dlc_boron', 'ego_dlc_mini_01'), ('ego_dlc_mini_01',)))
        self.assertEqual(dlcs.said('boron?,mini_01'), (('ego_dlc_boron', 'ego_dlc_mini_01'), ()))      # not known: it counts as here
        self.assertEqual(dlcs.said(''), ((), ()))
        for wrong in ('Boron', 'boron,', 'a b', '-', '?', 'boron-?', 'boron;x', ','.join(['x'] * 33)):
            self.assertIsNone(dlcs.said(wrong), wrong)
            self.assertIsNone(netplay.parse_request('HASDLC|' + wrong))
        self.assertEqual(netplay.parse_request(FIVE_HERE).kind, 'HASDLC')

    def test_the_words_fit_where_they_are_shown(self):
        self.assertEqual(dlcs.there(MINI), THERE)
        self.assertLessEqual(len(THERE), netplay.STEP_WHY_MAX)
        lines = dlcs.lacks_lines(MINI)
        self.assertIn('X4 on this PC runs without Hyperion Pack, Envoy Pack, which the host\'s game uses.', lines[0])
        for line in lines:
            self.assertLessEqual(len(line), netplay.LINE_MAX_CHARS)
        self.assertIn('Steam', lines[1])
        gogs = shop.words(lines, shop.GOG)                      # a player with GOG's X4 has no Steam to look into
        self.assertEqual(gogs[0], lines[0])
        self.assertNotIn('Steam', gogs[1])
        self.assertIn("GOG Galaxy has installed: look there at X4's DLC, start X4 Online anew and join again.", gogs[1])
        self.assertLessEqual(len(gogs[1]), netplay.LINE_MAX_CHARS)

    def test_a_pack_x4_was_not_given_stays_as_it_was_known(self):
        self.assertEqual(dlcs.not_loaded(SEVEN_DLCS, FIVE_DLCS), MINI)
        self.assertEqual(dlcs.not_loaded(FIVE_DLCS, FIVE_DLCS, MINI), MINI)     # a view without them says nothing of them
        self.assertEqual(dlcs.not_loaded(SEVEN_DLCS, SEVEN_DLCS, MINI), ())     # bought since: X4 runs with them now


class ThisPc(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        patcher = mock.patch.object(game, 'NOT_IN_VIEWS', frozenset({'ego_dlc_ventures'}))
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_the_backend_counts_what_x4_runs_with(self):
        backend = backend_of(self.root)
        self.assertEqual(sorted(backend.installed_dlcs()), sorted(SEVEN_DLCS))
        self.assertEqual(backend.not_loaded_dlcs(), ())
        self.assertEqual(backend.x4_has(*dlcs.said(FIVE_HERE[7:])), MINI)
        self.assertEqual(sorted(backend.installed_dlcs()), sorted(FIVE_DLCS))
        self.assertEqual(sorted(game.installed_dlcs(backend.game.install)), sorted(SEVEN_DLCS))   # the folders stay a view's business
        self.assertEqual(backend.game.dlcs_left_out(), ())                 # ... so X4 is not started again for them
        self.assertEqual(backend.x4_has(*dlcs.said(SEVEN_HERE[7:])), ())
        self.assertEqual(sorted(backend.installed_dlcs()), sorted(SEVEN_DLCS))
        self.assertEqual(backend.x4_has(*dlcs.said(SEVEN_HERE[7:].replace('mini_01', 'mini_01-'))), MINI[:1])   # switched off in there

    def test_x4s_own_rows_say_it_before_the_page_is_there(self):
        log = self.root / 'x4.log'
        log.write_text(STARTED + NOT_OWNED, encoding='utf-8')
        reader = lobby.Request(log)
        self.assertIsNone(reader.poll())
        self.assertEqual(reader.not_owned, MINI)
        backend = backend_of(self.root)
        flow = netplay.Flow.__new__(netplay.Flow)
        said = []
        flow.backend, flow.log = backend, said.append
        flow.x4_lacks(reader.not_owned)
        self.assertEqual(backend.not_loaded_dlcs(), MINI)
        self.assertEqual(sorted(backend.installed_dlcs()), sorted(FIVE_DLCS))
        self.assertIn('leaves out Hyperion Pack, Envoy Pack', said[0])

    def test_the_hosts_own_saved_game_needs_what_x4_runs_with(self):
        save = self.root / 'mine.xml.gz'
        save.write_bytes(make_save_bytes(SEVEN_DLCS))
        with self.assertRaises(netplay.JobFailed) as caught:
            nethost.check_continue_dlcs(save, dict(FIVE_DLCS), lacks=MINI)
        self.assertIn('runs without Hyperion Pack, Envoy Pack, which this saved game uses', caught.exception.lines[0])
        with self.assertRaises(netplay.JobFailed) as caught:
            nethost.check_continue_dlcs(save, dict(FIVE_DLCS))
        self.assertIn('does not have', caught.exception.lines[0])
        nethost.check_continue_dlcs(save, dict(SEVEN_DLCS), lacks=())

    def test_a_tests_x4_can_be_given_a_folder_it_does_not_take(self):
        install = make_fake_install(self.root, SEVEN_DLCS)
        linked = []
        with mock.patch.dict(os.environ, {game.TEST_NOT_LOADED_ENV: ','.join(MINI)}):
            view = game.create_view(install, self.root / 'view', junction=lambda target, link: linked.append(Path(link).name))
        self.assertEqual(sorted(linked), sorted(FIVE_DLCS))
        for name in MINI:
            text = (view / 'extensions' / name / 'content.xml').read_text(encoding='utf-8')
            self.assertNotIn(name, text)
        self.assertLessEqual(set(MINI), set(game.installed_dlcs(view)))    # the folder check alone still counts them


class Joining(FlowCase):
    """The host's game has seven packs, the friend's PC seven folders, the friend's X4 five packs."""
    def lobby_of(self, said=None):
        files = fakes.make_session(self.root / 'host-session', 2, save=make_save_bytes(SEVEN_DLCS))
        host = self.flow('host', fakes.network(None), master_url=None, host_files=files, auto_start=False)
        host.backend.installed_dlcs = lambda: dict(SEVEN_DLCS)
        host.request('HOST|1|2|LAN party')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        real = backend_of(self.root)
        for name in ('installed_dlcs', 'x4_has', 'x4_lacks', 'not_loaded_dlcs'):
            if hasattr(real, name):
                setattr(joiner.backend, name, getattr(real, name))
        if said:
            joiner.request(said)
        joiner.request(f'JOINCODE|127.0.0.1:{self.port}')
        return host, joiner

    def refused(self, host, joiner):
        self.wait_phase(joiner, 'error', 20)
        self.assertIn('X4 on this PC runs without Hyperion Pack, Envoy Pack', joiner.state.lines[0])
        self.assertIn('Steam', joiner.state.lines[1])

        def why():
            return [row['step'].get('why') for row in self.fields(host).get('away') or () if row['step']['what'] == 'error']
        self.assertTrue(fakes.wait_for(lambda: why() == [THERE], 20), (self.fields(host).get('away'), host.logs[-5:]))
        self.assertEqual(host.state.phase, 'hosting')          # the lobby stays open: the game was not started for nothing
        words = f'netplay: the join of player 2 failed: {THERE}'
        self.assertTrue(fakes.wait_for(lambda: words in host.logs, 5), host.logs[-5:])
        self.assertEqual(host.logs.count(words), 1)

    def test_refused_in_the_lobby_with_the_packs_names_on_both_pages(self):
        host, joiner = self.lobby_of(FIVE_HERE)
        self.refused(host, joiner)
        self.assertEqual(joiner.backend.installed, [])         # before its X4 was started for the game

    def test_x4s_word_may_come_while_the_friend_waits_for_the_start(self):
        host, joiner = self.lobby_of()
        self.wait_phase(joiner, 'waiting', 20)
        joiner.request(FIVE_HERE)
        self.refused(host, joiner)

    def test_the_reason_arrives_though_a_line_of_the_hosts_was_not_read(self):
        """A close over unread lines is a reset: Windows throws away with it what the host has not read yet."""
        listener = socket.create_server(('127.0.0.1', 0))
        self.addCleanup(listener.close)
        mine = socket.create_connection(listener.getsockname(), timeout=5)
        theirs, _address = listener.accept()
        self.addCleanup(theirs.close)
        lobby.send(theirs, {'here': [1, 2]})                    # nobody reads it
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.leave_step, job.step_sender = {'what': 'error', 'why': THERE}, object()

        def leave():
            job.lan_leaving(mine)
            mine.close()
        leaving = threading.Thread(target=leave, daemon=True)
        leaving.start()
        time.sleep(0.4)                                         # the host looks a little later
        lines = lobby.Lines(theirs)
        got = lines.poll()
        self.assertEqual(got, [{'step': {'what': 'error', 'why': THERE}}])
        self.assertTrue(lines.closed)
        theirs.close()
        leaving.join(1)                                         # the host closed: the friend goes at once
        self.assertFalse(leaving.is_alive())

    def test_an_x4_with_all_of_them_joins(self):
        _host, joiner = self.lobby_of(SEVEN_HERE)
        self.wait_phase(joiner, 'waiting', 20)
        self.assertFalse([line for line in joiner.logs if 'not with' in line])

    def test_an_error_in_x4s_list_refuses_nobody(self):
        _host, joiner = self.lobby_of(SEVEN_HERE.replace('mini_01', 'mini_01?'))
        self.wait_phase(joiner, 'waiting', 20)
        self.assertTrue([line for line in joiner.logs if 'X4 runs with 7 DLC pack(s); 1 of them it lists with an error' in line], joiner.logs[-5:])


class Load(unittest.TestCase):
    """X4 refuses the save all the same."""
    def setUp(self):
        self.now, self.told = 100.0, []
        self.guard = loadguard.OwnGame(refused=self.told.append, clock=lambda: self.now)

    def lines(self, *rows):
        for row in rows:
            self.guard.line(row + '\n')

    def test_x4s_refusal_ends_the_round_within_seconds(self):
        self.lines(FIRST, *REFUSED)
        self.assertIsNone(self.guard.poll())
        self.assertEqual(self.told, [])                        # X4 names one a row: nobody reads half of them
        self.now += 5
        self.assertIsNone(self.guard.poll())                   # X4 is still on its way back
        self.assertEqual(self.told, [MINI])
        self.lines(MENU)
        self.assertIsNone(self.guard.poll())                   # the others hear why first
        self.now += loadguard.REFUSED_TELL_S
        self.assertEqual(self.guard.poll(), 'refused')

    def test_both_names_are_told_once_with_the_menus_row(self):
        self.lines(FIRST, *REFUSED, MENU)
        self.assertEqual(self.told, [MINI])
        self.now += 2
        self.assertIsNone(self.guard.poll())
        self.assertEqual(self.told, [MINI])

    def test_without_the_menus_row_too(self):
        self.lines(FIRST, *REFUSED)
        self.now += loadguard.REFUSED_LATEST_S
        self.assertEqual(self.guard.poll(), 'refused')

    def test_a_load_that_goes_on_is_none(self):
        self.lines(FIRST, REFUSED[1])
        self.now += 1
        self.assertIsNone(self.guard.poll())
        self.lines(SECOND)
        self.assertEqual(self.told, [MINI[1:], ()])
        self.now += 100
        self.assertIsNone(self.guard.poll())
        self.lines(MENU)                                       # (a menu without a refusal is another matter)
        self.now += 100
        self.assertIsNone(self.guard.poll())

    def test_the_round_ends_here_and_the_others_do_not_wait(self):
        lines, page = [], netlobby.LobbyGame.__new__(netlobby.LobbyGame)
        page.start = lambda form: self.fail('X4 was started again for a save it does not take')
        page.over_round = None
        flow = mock.Mock(session_info={})
        o = netlobby.SimpleNamespace(lane=1, rejoin=None)
        guard = netlobby.load_guard(o, flow, page, 5.0, lines.append)
        board = loadview.begin(2, 2, 1000)
        self.addCleanup(loadview.end)
        for row in (FIRST, *REFUSED, MENU):
            guard.line(row)
        self.assertEqual(board.own_step(), {'what': 'error', 'done': None, 'why': THERE})     # this player's step says it
        self.assertEqual(page.not_loaded, MINI)                # ... and the next join knows
        start = netplay.SessionStart(2, 2, '127.0.0.1', 47010, 'a' * 32, 1000, Path('o'), Path('s'), 'direct')
        with mock.patch.object(session, 'Alive') as told:
            told.return_value.start.return_value = told.return_value
            result = netlobby.over_again(o, flow, page, start, None, Path('r'), {'load_again': 'refused', 'exited': {}}, lines.append)
        told.return_value.gone.assert_called_once_with(1)
        self.assertEqual((result['outcome'], result['error']), ('failed', True))
        self.assertIn('runs without Hyperion Pack, Envoy Pack, which this game uses', progress.plain_reason(result['ended']))
        self.assertTrue(any('the others do not wait' in line for line in lines), lines)


class HostsView(unittest.TestCase):
    """The load window and the host's page while the friend's X4 refuses the save."""
    def setUp(self):
        self.now = 1000.0
        self.board = loadview.begin(1, 2, 1000, clock=lambda: self.now)
        self.addCleanup(loadview.end)
        self.board.names([{'slot': 1, 'name': 'Anna', 'host': True}, {'slot': 2, 'name': 'Ben'}])

    def test_the_friends_step_reaches_the_host(self):
        self.board.take_master({'players': [{'slot': 2, 'name': 'Ben', 'step': dict(loadview.step_for('read', 3, 5), age_s=1)}]})
        self.assertEqual([row['state'] for row in self.board.view()['rows']], ['loading', 'loading'])
        self.assertEqual(loadview.refusals(), [])
        sent = []
        theirs = loadview.Board(2, 2, 1000, clock=lambda: self.now)      # what the friend's launcher says
        theirs.own_refusal = THERE
        sender = netplay.StepSender(sent.append, inline=True, log=lambda line: None)
        step = theirs.own_step()
        sender.put(step['what'], step.get('done'), None, step.get('why'))
        self.board.take_master({'players': [{'slot': 2, 'name': 'Ben', 'step': dict(sent[0], age_s=0)}]})
        self.board.take_master({'players': [{'slot': 1, 'name': 'Anna'}]})   # the slot is gone from the lobby: the word stays
        shown = self.board.view()
        self.assertEqual([row['state'] for row in shown['rows']], ['loading', 'refused'])
        self.assertEqual(shown['head'], f'Ben cannot load this game: {THERE}. The game goes on without that player.')
        self.assertEqual(loadview.refusals(), [f'Ben cannot load this game: {THERE}.'])
        self.assertIn('refused', progresswin.LOAD_STATES)
        self.assertEqual(self.board.export()[1]['step'], {'what': 'error', 'why': THERE})      # a LAN game's other friends

    def test_over_the_hosts_own_lobby_too_and_taken_back(self):
        self.board.take(2, {'what': 'error', 'why': THERE}, 0, self.now)
        self.assertEqual(len(loadview.refusals()), 1)
        self.board.take(2, loadview.step_for('build', 1, 9), 0, self.now)
        self.assertEqual(loadview.refusals(), [])


@unittest.skipUnless(views.LuaRuntime, 'needs lupa (LuaJIT)')
class PageAsks(views.Views):
    """The page asks X4 for its extensions once and tells the launcher."""
    def told(self, extra, lobby_config='{netplay = true}'):
        lua, g = self.start(lobby=lobby_config, extra=extra)
        lua.execute("X4LAN_LOBBY.tell_packs(); X4LAN_LOBBY.tell_packs()")
        return [text for text in self.requests(g) if text.startswith('HASDLC')], self.logs(g)

    LIST = """function GetExtensionList() return {%s} end\n"""
    ROWS = ("{id='ego_dlc_terran', enabled=true}, {id='ego_dlc_mini_01', enabled=false}, {id='ego_dlc_boron', enabled=true, error=3}, "
            "{id='x4_lan_lab', enabled=true}, {id='ws_123', enabled=true}")

    def test_the_packs_x4_runs_with(self):
        self.assertEqual(self.told(self.LIST % self.ROWS)[0], ['HASDLC|boron?,mini_01-,terran'])

    def test_a_change_for_the_next_start_is_not_this_ones(self):
        changed = 'function HaveExtensionSettingsChanged() return true end\n'
        self.assertEqual(self.told(self.LIST % self.ROWS + changed)[0], ['HASDLC|boron?,mini_01,terran'])

    def test_nothing_is_said_when_x4_does_not_answer(self):
        for extra in ('', self.LIST % '', "function GetExtensionList() error('x') end\n"):
            self.assertEqual(self.told(extra)[0], [], extra)
        self.assertEqual(self.told(self.LIST % self.ROWS, '{}')[0], [])


if __name__ == '__main__':
    unittest.main()
