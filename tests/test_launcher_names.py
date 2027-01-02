"""names-1 (10 Dec, the owner: "picking player names from steam user names and also showing in saves which slots ppl
were in before and letting them choose between them"): the page's NAME request, the flow's player_name, and a joiner of
a continued game taking its own slot back. Fakes only: no X4, no master, no Steam."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import netjoin, netkit, netlobby, netplay, savedgames  # noqa: E402


class NameRequest(unittest.TestCase):
    def test_the_page_sends_its_name(self):
        request = netplay.parse_request('NAME|Player One')
        self.assertEqual((request.kind, request.text), ('NAME', 'Player One'))
        self.assertEqual(netplay.request_text(request), 'NAME|Player One')
        self.assertEqual(netplay.parse_request('NAME|').text, '')                     # back to the Steam name
        self.assertNotIn('Player One', netplay.describe(request))                    # the log keeps no name

    def test_the_flow_keeps_and_shows_it(self):
        import netplay_fakes as fakes
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'player.json'

            class Backend(fakes.FakeBackend):
                def player_name(self):
                    from lockstep.launcher import playername
                    return playername.resolve('', '', path=path, steam=lambda: 'PlayerSteam')

                def chat_name(self):
                    return self.player_name()[0]

            kit = netkit.Kit(fakes.release_kit(Path(d) / 'kit', release='0123456789ab-ba9876543210'))
            config = netplay.FlowConfig(kit=kit, release=kit.release, master_url='http://master.example.org:47100',
                                        port=47000, load_wait=20)
            with mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(path), 'X4LS_STEAM_NAME': ''}):
                flow = netplay.Flow(config, Backend(Path(d) / 'work'), net=fakes.network(fakes.FakeMaster()),
                                    log=lambda *_: None)
                try:
                    self.assertEqual(flow.state.view()[3]['player_name']['name'], 'PlayerSteam')
                    flow.request('NAME|Player  Two')
                    self.assertEqual(flow.state.view()[3]['player_name'], {'name': 'Player Two', 'source': 'page', 'from': 'your own'})
                    self.assertEqual(flow.chat_name(), 'Player Two')
                    flow.request('NAME|')
                    self.assertEqual(flow.state.view()[3]['player_name']['source'], 'steam')
                finally:
                    flow.cancel()

    def test_test_lanes_keep_their_own_names(self):
        with mock.patch.dict(os.environ, {'X4LS_STEAM_NAME': '', 'X4LS_PLAYER_FILE': str(Path(tempfile.gettempdir()) / 'none-names1' / 'p.json')}), \
                mock.patch('lockstep.launcher.playername.steam_persona_name', return_value='PlayerSteam'), \
                mock.patch('lockstep.launcher.savedgames.profile_chat_name', return_value=''):
            own = type('O', (), {'chat_name': None, 'lane': 1, 'own_lobby': True})()
            lane = type('O', (), {'chat_name': None, 'lane': 2, 'own_lobby': False})()
            given = type('O', (), {'chat_name': 'PlayerB', 'lane': 2, 'own_lobby': False})()
            self.assertEqual(netlobby.player_name(own, netlobby.profile.PROFILES[0]), ('PlayerSteam', 'steam'))
            self.assertEqual(netlobby.player_name(lane, netlobby.profile.PROFILES[1]), ('', 'none'))
            self.assertEqual(netlobby.player_name(given, netlobby.profile.PROFILES[1]), ('PlayerB', 'given'))


SESSION = {'players': 3, 'saved_game': {'id': 'ab' * 8}, 'continue': {'late': [3]}}


class OwnPlace(unittest.TestCase):
    def test_the_plan(self):
        mine = {'slot': 2, 'how': 'saved', 'slots': []}
        self.assertEqual(netjoin.place_plan(SESSION, 2, mine, 3), ([], None))       # given its own
        slots, note = netjoin.place_plan(SESSION, 1, mine, 3)
        self.assertEqual(slots, [2])
        self.assertIn('Player 2, your player last time, is taken', note)
        self.assertEqual(netjoin.place_plan(SESSION, 1, dict(mine, how='name'), 3)[0], [2])
        self.assertEqual(netjoin.place_plan(SESSION, 1, dict(mine, how='host'), 3), ([], None))   # no own slot known
        self.assertEqual(netjoin.place_plan(SESSION, 2, None, 3)[0], [3])          # a new player on a returning place
        self.assertEqual(netjoin.place_plan(SESSION, 3, None, 3), ([], None))     # the new place
        self.assertEqual(netjoin.place_plan(dict(SESSION, **{'continue': {}}), 2, None, 3), ([], None))   # no new places

    def test_the_name_among_the_saves_names(self):
        self.assertEqual(netjoin.named_slot({'1': 'PlayerOne', '2': 'PlayerTwo'}, 'playertwo'), 2)
        self.assertEqual(netjoin.named_slot({'1': 'PlayerOne', '2': 'PlayerTwo'}, 'PlayerTwo (2)'), 2)
        self.assertIsNone(netjoin.named_slot({'1': 'Same', '2': 'same'}, 'Same'))   # two: none
        self.assertIsNone(netjoin.named_slot(None, 'PlayerTwo'))
        self.assertIsNone(netjoin.named_slot({'1': 'PlayerOne'}, ''))

    def test_the_slot_list_with_the_own_record(self):
        info = [{'slot': 1, 'last': 'PlayerOne', 'new': False}, {'slot': 3, 'last': '', 'new': True}]
        record = {'slot': 2, 'how': 'saved', 'slots': [
            {'slot': 1, 'name': 'PlayerOne', 'when': 'Today 9:40 PM'}, {'slot': 2, 'name': 'PlayerTwo', 'when': 'Today 9:40 PM'}]}
        self.assertEqual(netjoin.with_own_record(info, record), [
            {'slot': 1, 'last': 'PlayerOne', 'new': False, 'when': 'Today 9:40 PM'},
            {'slot': 2, 'last': 'PlayerTwo', 'new': False, 'when': 'Today 9:40 PM', 'yours': True},
            {'slot': 3, 'last': '', 'new': True}])
        self.assertIs(netjoin.with_own_record(info, None), info)

    def job(self, record=None, slot_names=None, taken=()):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = mock.Mock()
        job.flow.chat_name.return_value = 'PlayerTwo'
        job.flow.net = {}
        moves = []

        class Master:
            def take_slot(self, game_id, ticket, slot):
                if slot in taken:
                    raise OSError('409 taken')
                moves.append(slot)
                return {'slot': slot}

            def lobby(self, game_id, ticket, since=0, wait=25):
                return {'slot_names': slot_names or {}}
        game = {'master': Master(), 'game_id': 'g' * 16, 'ticket': 't' * 32, 'slot': 1}
        return job, game, moves

    def test_a_returning_player_joining_first_takes_its_own_slot(self):
        """B joins before A: the master gave B slot 1 (in order: a save without names); B's own saves say player 2."""
        job, game, moves = self.job()
        with mock.patch.object(netjoin, 'own_record_of', return_value={'slot': 2, 'how': 'saved', 'slots': []}):
            self.assertTrue(job.claim_own_place(game, SESSION, 3))
        self.assertEqual((moves, game['slot']), ([2], 2))
        job, game, moves = self.job(taken=(2,))
        with mock.patch.object(netjoin, 'own_record_of', return_value={'slot': 2, 'how': 'saved', 'slots': []}):
            self.assertTrue(job.claim_own_place(game, SESSION, 3))          # taken by someone else: it stays, says so
        self.assertEqual(game['slot'], 1)
        self.assertIn('your player last time, is taken', game['slot_note'])

    def test_a_pc_without_the_save_finds_its_slot_by_name(self):
        job, game, moves = self.job(slot_names={'1': 'PlayerOne', '2': 'PlayerTwo'})
        with mock.patch.object(netjoin, 'own_record_of', return_value=None):
            self.assertTrue(job.claim_own_place(game, SESSION, 3))
        self.assertEqual(game['slot'], 2)

    def test_a_new_player_moves_to_a_new_place_or_waits(self):
        job, game, moves = self.job(slot_names={'1': 'PlayerOne', '2': 'PlayerSix'})
        with mock.patch.object(netjoin, 'own_record_of', return_value=None):
            self.assertTrue(job.claim_own_place(game, SESSION, 3))
        self.assertEqual(game['slot'], 3)
        job, game, moves = self.job(slot_names={'1': 'PlayerOne', '2': 'PlayerSix'}, taken=(3,))
        with mock.patch.object(netjoin, 'own_record_of', return_value=None):
            self.assertFalse(job.claim_own_place(game, SESSION, 3))         # no new place free: PlaceTaken, asked again


class Factions(unittest.TestCase):
    def test_a_company_changes_hands_only_by_the_hosts_allow(self):
        from lockstep.launcher import nethost
        names = {1: 'PlayerOne', 2: 'PlayerTwo', 3: 'PlayerSix'}
        players = [{'slot': 1, 'host': True, 'name': 'PlayerOne'}, {'slot': 2, 'name': 'PlayerTwo'},
                   {'slot': 3, 'name': 'PlayerNew'}]
        self.assertEqual(nethost.takeover_rows(players, names, set()), [{'slot': 3, 'name': 'PlayerNew', 'last': 'PlayerSix'}])
        allowed = {(3, savedgames.name_key('PlayerNew'))}
        self.assertEqual(nethost.takeover_rows(players, names, allowed), [])
        players[2]['name'] = 'PlayerOther'                                     # someone else sits there now: asked again
        self.assertEqual(len(nethost.takeover_rows(players, names, allowed)), 1)
        self.assertIn("sits in PlayerSix's company (player 3)", nethost.takeover_lines(nethost.takeover_rows(players, names, set()))[0])
        self.assertEqual(netplay.parse_request('ALLOW|3').slot, 3)
        self.assertEqual(netplay.request_text(netplay.parse_request('ALLOW|3')), 'ALLOW|3')

        class Host:
            saved = {'mode': 'factions', 'names': names}
            flow = mock.Mock()
        game = {}
        self.assertEqual(len(nethost.HostJob.takeovers(Host(), game, players)), 1)
        self.assertEqual(nethost.HostJob.takeovers(Host(), game, players, netplay.Request('ALLOW', slot=3)), [])
        Host.saved = {'mode': 'coop', 'names': names}
        self.assertEqual(nethost.HostJob.takeovers(Host(), {}, players), [])   # coop: no confirmation

    def resync_host(self, names, seated):
        from lockstep.launcher import nethost

        class Host:
            saved = {'mode': 'factions', 'names': names}
            flow = mock.Mock()
            config = mock.Mock(rejoin={'role': 'host', 'seated': seated})
        return nethost, Host()

    def test_after_a_resync_every_player_keeps_its_company_without_allow(self):
        # The desync save's in-game chat names differ in form from the lobby's names (the case of the owner's 18 Dec
        # game): before the fix every joiner was a 'takeover' and the round after the resync waited for Allow.
        for players_n in (2, 3):
            names = {k: f'InGame{k}' for k in range(1, players_n + 1)}
            players = [{'slot': 1, 'host': True, 'name': 'Lobby1'}] + [
                {'slot': k, 'name': f'Lobby{k}', 'ready': True} for k in range(2, players_n + 1)]
            seated_before = {str(k): f'Lobby{k}' for k in range(2, players_n + 1)}   # rejoin info: JSON keys
            nethost, host = self.resync_host(names, seated_before)
            self.assertEqual(len(nethost.takeover_rows(players, names, set())), players_n - 1)   # the old judgement
            game = {}
            self.assertEqual(nethost.HostJob.takeovers(host, game, players), [])
            self.assertEqual(game['seated'], {k: f'Lobby{k}' for k in range(2, players_n + 1)})   # for the next resync
            self.assertEqual(nethost.HostJob.takeovers(host, game, players), [])   # every later poll: still nobody

    def server(self, names, players_max=5, **again):
        from lockstep.launcher import nethost
        host = self.resync_host(names, {})[1]
        host.config.rejoin.update(again)
        host.moved, host.sent = [], []
        host.own_slot = lambda: 1
        host.move = lambda game, lan, slot, to: host.moved.append((slot, to))
        host.kick = lambda game, lan, slot: host.sent.append(slot)
        host.nobody_allows = lambda *args: nethost.HostJob.nobody_allows(host, *args)
        env = mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'})
        env.start()
        self.addCleanup(env.stop)
        game = {'players_max': players_max}
        clock = mock.patch.object(nethost.time, 'monotonic', lambda: self.now)
        self.now = 1000.0
        clock.start()
        self.addCleanup(clock.stop)
        return host, game, lambda *rows, stamp=None: nethost.HostJob.takeovers(host, game, [{'slot': 1, 'host': True}, *rows], stamp=stamp)

    def test_at_a_server_nobody_gets_another_names_company_and_nobody_waits_for_allow(self):
        from lockstep.launcher import nethost
        host, game, look = self.server({1: 'Server', 2: 'Ben', 3: 'Ann'}, friends={'4': {'key': savedgames.name_key('Stranger')}})
        self.assertEqual(look({'slot': 2, 'name': 'Ben'}), [])                  # the place's own name
        stranger = {'slot': 3, 'name': 'Stranger'}
        self.assertEqual(len(look({'slot': 2, 'name': 'Ben'}, stranger)), 1)    # until he sits elsewhere no round begins with him in it
        self.assertEqual((host.moved, host.sent), ([(3, 4)], []))               # the place the host had made for him
        self.assertEqual(look({'slot': 2, 'name': 'Ben'}, dict(stranger, slot=4)), [])
        for _ in range(3):
            self.now += nethost.MOVED_AGAIN_S
            look(stranger)                                                      # he sits down there again and again
        self.assertEqual((host.moved, host.sent), ([(3, 4)] * 3, [3]))

    def test_at_a_server_an_old_answer_moves_nobody_twice(self):
        """share-audit: behind the move the lobby server's last answer stays the old one for seconds, and it is looked at five times a
        second. Ann sits down in her own place meanwhile: the second move put the stranger back there and her into his place, and
        the fourth look put her out."""
        host, game, look = self.server({1: 'Server', 2: 'Ben', 3: 'Ann'}, friends={'4': {'key': savedgames.name_key('Stranger')}})
        stranger = {'slot': 3, 'name': 'Stranger'}
        for _ in range(20):
            self.assertEqual(len(look(stranger, stamp=7)), 1)                   # no round begins on it
            self.now += 0.2
        self.assertEqual((host.moved, host.sent), ([(3, 4)], []))
        look(stranger, stamp=8)                                                 # another's word came in between: still from before the move
        self.assertEqual((host.moved, host.sent), ([(3, 4)], []))
        self.now += 60
        look(stranger, stamp=8)
        self.assertEqual(len(host.moved), 2)                                    # a new answer a minute later: he sits there again
        self.now += 60
        look(stranger, stamp=8)
        self.assertEqual((len(host.moved), host.sent), (2, []))                 # the line is slow: the same answer is no new one
        self.assertEqual(look({'slot': 3, 'name': 'Ann'}, dict(stranger, slot=4), stamp=9), [])
        self.assertEqual((len(host.moved), host.sent), (2, []))                 # her place stays hers

    def test_at_a_server_one_who_goes_back_to_his_old_name_gets_that_names_place(self):
        """soak, 1 Jan 7:05 AM: one PC had played as 'two' (place 3), then as 'six' (place 4). Under 'two' again its launcher took place 4,
        its newest one, and it was put out each time, for the room makes no new place for a name it knows."""
        names, two = {1: 'Server', 2: 'Ben', 3: 'two', 4: 'six'}, {'slot': 4, 'name': 'two'}
        host, game, look = self.server(names, players_max=4, parked=[4])
        self.assertEqual(len(look({'slot': 2, 'name': 'Ben'}, two, stamp=1)), 1)
        self.assertEqual((host.moved, host.sent), ([(4, 3)], []))
        self.assertEqual(look({'slot': 2, 'name': 'Ben'}, dict(two, slot=3), stamp=2), [])      # his company, and the round begins
        self.assertEqual((host.moved, host.sent), ([(4, 3)], []))
        # the save has the name in another form than the lobby
        host, game, look = self.server({**names, 3: 'In game'}, players_max=4, parked=[3, 4], sat_as={'3': savedgames.name_key('two')})
        look(two, stamp=1)
        self.assertEqual((host.moved, host.sent), ([(4, 3)], []))
        self.assertEqual(look(dict(two, slot=3), stamp=2), [])
        # another PC of that name sits in it: that one stays
        host, game, look = self.server(names, players_max=4, parked=[4])
        self.assertEqual(len(look({'slot': 3, 'name': 'two'}, two)), 1)
        self.assertEqual((host.moved, host.sent), ([], [4]))
        # the place of his name is none of this round's
        host, game, look = self.server({1: 'Server', 2: 'six', 5: 'two'}, players_max=3, parked=[2, 5])
        look(dict(two, slot=2))
        self.assertEqual((host.moved, host.sent), ([(2, 3)], []))

    def test_at_a_server_without_a_place_for_him_he_has_to_ask_again(self):
        host, game, look = self.server({1: 'Server', 2: 'Ben', 3: 'Ann'}, players_max=3, parked=[3])
        look({'slot': 3, 'name': 'Stranger'})
        self.assertEqual((host.moved, host.sent), ([], [3]))

    def test_at_a_server_a_seat_of_the_ended_round_is_no_newcomers(self):
        """Ann is on her way back; one out of the waiting room sits down in her place."""
        host, game, look = self.server({1: 'Server', 2: 'Ben', 3: 'Ann'}, seated={'3': 'Ann'},
                                       friends={'4': {'key': savedgames.name_key('Stranger')}})
        look({'slot': 3, 'name': 'Stranger'})
        self.assertEqual(host.moved, [(3, 4)])
        host.moved.clear()
        self.assertEqual(look({'slot': 3, 'name': 'Ann B'}), [])                # she changed her name while she played: her seat is hers
        self.assertEqual(host.moved, [])

    def test_at_a_server_one_who_does_not_get_ready_goes_out(self):
        """Whatever his launcher stands at: nobody sits there to remove him, and everybody waited with him."""
        from lockstep.launcher import nethost
        host, game, _look = self.server({1: 'Server', 2: 'Ben', 3: 'Ann'})
        ben, now = {'slot': 2, 'name': 'Ben', 'ready': True}, [1000.0]
        with mock.patch.object(nethost.time, 'monotonic', lambda: now[0]):
            def after(seconds, step):
                """The seconds until he is out (at most so many); step(t): what his launcher says then."""
                began = now[0]
                host.sent.clear()
                while now[0] - began <= seconds:
                    nethost.HostJob.nobody_waits_for(host, game, [{'slot': 1, 'host': True}, ben, dict({'slot': 3, 'name': 'Ann', 'ready': False},
                                                                                                       **step(now[0] - began))])
                    if host.sent:
                        return now[0] - began
                    now[0] += 1
            self.assertEqual(after(900, lambda t: {}), nethost.STILL_S)
            self.assertEqual(after(900, lambda t: {'step': {'what': 'download', 'done': 0.4, 'age_s': int(t)}}), nethost.STILL_S)
            self.assertEqual(after(900, lambda t: {'step': {'what': 'download', 'done': t / 900}}), nethost.UNREADY_S)   # a very slow line
            self.assertIsNone(after(290, lambda t: {}))
            nethost.HostJob.nobody_waits_for(host, game, [{'slot': 1, 'host': True}, ben])      # he went: a new try has its own time
            self.assertIsNone(after(290, lambda t: {}))
            # his launcher comes back to the waiting room by itself: nobody loads and stands for him again at once
            self.assertEqual(list(host.config.rejoin['failed']), [savedgames.name_key('Ann')])
            self.assertRegex(str(host.flow.log.call_args_list[0]), r'the place is kept; not let in again before [1-9]\d?:\d\d [AP]M')
            os.environ.pop('X4LS_SERVER_SLOT')                                  # a host sits there: he has the Remove button
            self.assertIsNone(after(2000, lambda t: {}))

    def test_who_held_a_round_up_stays_out_for_a_while(self):
        from lockstep.launcher import failedjoin
        clock, ann = [5000.0], savedgames.name_key('Ann')
        failed = failedjoin.held_up({'other': [4990.0]}, ann, now=clock[0])
        fails = failedjoin.Failures({}, failed, clock=lambda: clock[0])
        self.assertEqual(fails.out(), {ann: failedjoin.AGAIN_S})                # at the first time already, and nobody else
        clock[0] += failedjoin.AGAIN_S
        self.assertEqual(fails.out(), {})
        failed = failedjoin.held_up(fails.failed, ann, now=clock[0])            # and once more, twenty minutes behind it or sooner
        self.assertEqual(failedjoin.Failures({}, failed, clock=lambda: clock[0]).out(), {ann: failedjoin.OFTEN_S})
        clock[0] += failedjoin.OFTEN_S + failedjoin.WITHIN_S
        self.assertEqual(failedjoin.Failures({}, failedjoin.held_up(failed, ann, now=clock[0]), clock=lambda: clock[0]).out(), {ann: failedjoin.AGAIN_S})
        self.assertEqual(list(failedjoin.held_up(None, '')), [failedjoin.NO_NAME])

    def test_the_names_of_the_lobby_are_kept_over_the_rounds(self):
        from lockstep.launcher import nethost, serverplaces
        kept = nethost.sat_as({'sat_as': {'2': 'k2', '3': 'k3'}}, {3: 'Ann', 4: ''})
        self.assertEqual(kept, {'2': 'k2', '3': savedgames.name_key('Ann')})
        info = {'names': {'2': 'Ben'}, 'seated': {}, 'sat_as': kept}
        left = serverplaces.info_left(info, {2: serverplaces.key_of('Ben')})    # a place let go in SETTINGS is nobody's
        self.assertEqual(left['sat_as'], {'3': savedgames.name_key('Ann')})

    def test_after_a_resync_a_nameless_player_in_its_old_slot_keeps_its_company(self):
        names = {1: 'InGame1', 2: 'InGame2'}
        nethost, host = self.resync_host(names, {'2': ''})
        players = [{'slot': 1, 'host': True}, {'slot': 2, 'ready': True}]
        self.assertEqual(nethost.HostJob.takeovers(host, {}, players), [])

    def test_after_a_resync_a_seat_swap_still_asks(self):
        names = {1: 'InGame1', 2: 'InGame2', 3: 'InGame3'}
        nethost, host = self.resync_host(names, {'2': 'Lobby2', '3': 'Lobby3'})
        players = [{'slot': 1, 'host': True, 'name': 'Lobby1'}, {'slot': 2, 'name': 'Lobby3'},   # 3's player in slot 2
                   {'slot': 3, 'name': 'Lobby2'}]                                               # and 2's in slot 3
        rows = nethost.HostJob.takeovers(host, {}, players)
        self.assertEqual([row['slot'] for row in rows], [2, 3])

    def test_after_a_resync_the_seat_decides_whatever_the_name(self):
        # The owner's game of 18 Dec night (0.27.2, own companies, a mod's start per player row, the real master):
        # player 2 sat in slot 2 in both rounds, but its shown lobby name had another key in the continued round
        # (playername.resolve: page / the profile's /name / Steam); the host had to Allow it into its own company.
        names = {1: 'InGame1', 2: 'InGame2', 3: 'InGame3'}
        for now in ('Lobby2 renamed', '', 'InGame2', 'Stranger'):
            nethost, host = self.resync_host(names, {'2': 'Lobby2', '3': 'Lobby3'})
            players = [{'slot': 1, 'host': True, 'name': 'Lobby1'}, {'slot': 2, 'name': now, 'ready': True},
                       {'slot': 3, 'name': 'Lobby3', 'ready': True}]
            self.assertEqual(nethost.HostJob.takeovers(host, {}, players), [], now)
        nethost, host = self.resync_host(names, {'2': ''})   # nameless before, named now: its seat
        self.assertEqual(nethost.HostJob.takeovers(host, {}, [{'slot': 2, 'name': 'Lobby2'}]), [])

    def test_after_a_resync_a_player_who_came_in_while_it_ran_keeps_its_company(self):
        # A player who came into the ended round while it ran (not in the lobby's seats taken before its start): every
        # slot the ended round played (the desync save's players, not parked) is its returning player's own.
        names = {1: 'InGame1', 2: 'InGame2'}
        for seated in ({}, {'3': 'Lobby3'}):   # nobody seated at the start; another player seated, 2 came in later
            nethost, host = self.resync_host(names, seated)
            players = [{'slot': 1, 'host': True, 'name': 'Lobby1'}, {'slot': 2, 'name': 'Lobby2', 'ready': True}]
            self.assertEqual(nethost.HostJob.takeovers(host, {}, players), [])
            self.assertIn('no Allow needed', host.flow.log.call_args[0][0])

    def test_after_a_resync_a_parked_slot_still_asks(self):
        # a slot the ended round played without (its ships parked): not that round's player, the host's Allow decides
        names = {1: 'InGame1', 2: 'InGame2'}
        nethost, host = self.resync_host(names, {})
        host.config.rejoin['parked'] = [2]
        players = [{'slot': 1, 'host': True}, {'slot': 2, 'name': 'Someone'}]
        self.assertEqual([row['slot'] for row in nethost.HostJob.takeovers(host, {}, players)], [2])

    def test_a_new_player_in_a_continued_game_still_asks(self):
        # a slot the save names nobody in (a new player's slot): no takeover row at all, as before; a continue from the
        # page (no rejoin info) with someone else in a saved slot: the host's Allow
        names = {1: 'InGame1', 2: 'InGame2'}
        nethost, host = self.resync_host(names, {'2': 'Lobby2'})
        players = [{'slot': 1, 'host': True}, {'slot': 2, 'name': 'Lobby2'}, {'slot': 3, 'name': 'NewOne'}]
        self.assertEqual(nethost.HostJob.takeovers(host, {}, players), [])
        self.assertEqual(nethost.resync_back(players, {}, None), [])

    def test_no_resync_round_no_change(self):
        from lockstep.launcher import nethost
        names = {1: 'PlayerOne', 2: 'PlayerTwo'}
        players = [{'slot': 1, 'host': True}, {'slot': 2, 'name': 'PlayerNew'}]

        class Host:   # a Continue from the page: no rejoin info, the host's Allow decides as before
            saved = {'mode': 'factions', 'names': names}
            flow = mock.Mock()
            config = mock.Mock(rejoin=None)
        self.assertEqual(len(nethost.HostJob.takeovers(Host(), {}, players)), 1)
        self.assertEqual(nethost.resync_back(players, None), [])
        self.assertEqual(nethost.resync_back(players, {}), [])

    def test_the_rejoin_info_carries_the_seats(self):
        from lockstep.launcher import nethost
        job = mock.Mock(spec=['flow', 'config', 'own_slot', 'lan_candidates'])
        job.flow.session_info = {'game_name': 'g'}
        job.config.port, job.config.rejoin = 47000, None
        job.own_slot.return_value = 1
        start = mock.Mock(mode='master', clients=3, token='', relay=None, stand_in=(), open_slots=(), gone_at_start=())
        game = {'seated': {2: 'Lobby2', 3: ''}, 'code': 'C', 'game_id': 'x', 'secret': 's'}
        info = nethost.HostJob.rejoin_info(job, start, game)
        self.assertEqual(info['seated'], {'2': 'Lobby2', '3': ''})
        self.assertEqual(nethost.resync_back([{'slot': 2, 'name': 'lobby2 '}, {'slot': 3}], info['seated']),
                         [(2, savedgames.name_key('Lobby2')), (3, None)])

    def test_the_continue_knows_the_players_of_older_sessions(self):
        from lockstep.launcher import nethost
        with mock.patch.object(savedgames, 'own_record', return_value={'slots': [
                {'slot': 1, 'name': 'PlayerOne'}, {'slot': 2, 'name': 'PlayerTwo'}, {'slot': 3, 'name': ''}]}):
            saved = nethost.with_older_names({'game': 'ab' * 8, 'names': {1: 'PlayerOne'}}, Path('runs'))
        self.assertEqual(saved['names'], {1: 'PlayerOne', 2: 'PlayerTwo'})


class Saves(unittest.TestCase):
    def test_the_save_names_keys_survive_the_suffix(self):
        self.assertEqual(savedgames.slot_keys({'names': {1: 'A', 2: 'PlayerTwo (2)'}}), {'2': savedgames.name_key('PlayerTwo')})


if __name__ == '__main__':
    unittest.main()
