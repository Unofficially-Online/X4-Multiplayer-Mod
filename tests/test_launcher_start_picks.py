"""A start pick per player (starts-mod, 18 Dec; the owner: 'people bring their own, even modded, joiners as well as the
host'): each joiner picks one of the game's starts on its own page (CARD|start:<id>), the pick travels as its ready's
'card' (the field the master already passes), the host checks it against its start's others_rows and makes that slot's
start (netkit.set_slot_starts -> new-session --start K=<id> --omit K=world). Synthetic: no X4, no master."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))

from lockstep.launcher import customstarts, masterclient, netjoin, netkit, nethost   # noqa: E402

BASE = 'x4ep1_gamestart_terran1'
ROWS = [{'id': BASE, 'label': 'Terran Cadet'}, {'id': 'x4ep1_gamestart_argon1', 'label': 'Argon'},
        {'id': 'eod_lostfish', 'label': 'Lost Fish', 'galaxy': True, 'players': True, 'mod': 'atf'},
        {'id': 'eod_honest_businessman', 'label': 'Businessman', 'galaxy': True, 'players': True, 'mod': 'atf'},
        {'id': 'eod_far', 'label': 'Far', 'galaxy': True, 'universe': 'xu_other', 'mod': 'atf'},
        {'id': 'eod_host_only', 'label': 'Host only', 'galaxy': True, 'mod': 'atf'}]
for _row in ROWS:
    _row.setdefault('story', False)


def row(slot, start=None, host=False):
    out = {'slot': slot, 'host': host}
    if start:
        out['card'] = customstarts.pick_card(start)
    return out


class Env(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (customstarts.SWITCH_ENV, customstarts.MY_CARD_ENV, netkit.SLOT_STARTS_ENV, netkit.PLAYER_CARDS_ENV,
                     netkit.PLAYERS_START_ENV):
            os.environ.pop(name, None)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)


class PickTest(Env):
    def test_a_pick_is_a_card_of_its_own_form_and_needs_no_editor_switch(self):
        os.environ[customstarts.MY_CARD_ENV] = 'start:eod_lostfish'
        card = customstarts.my_card()
        self.assertEqual(card, {'card': 'start', 'name': 'eod_lostfish', 'start': 'eod_lostfish', 'sha256': 'start:eod_lostfish'})
        self.assertEqual(customstarts.check_pick(dict(card)), card)
        for bad in ({'card': 'start', 'start': 'Bad Id!'}, {'card': 'start', 'start': 'a', 'xml': '<x/>'}, {'card': 1}):
            with self.assertRaises(customstarts.CardError):
                customstarts.check_pick(bad)
        os.environ[customstarts.SWITCH_ENV] = '0'
        os.environ[customstarts.MY_CARD_ENV] = 'some editor save'   # an editor card still needs the switch
        self.assertIsNone(customstarts.my_card())

    def test_three_slots_three_starts_checked_against_the_hosts_list(self):
        allowed = {'x4ep1_gamestart_argon1': 'Argon', 'eod_lostfish': 'Lost Fish', 'eod_honest_businessman': 'B'}
        rows = [row(1, 'eod_lostfish', host=True), row(2, 'eod_lostfish'), row(3, 'eod_honest_businessman'),
                row(4, 'x4ep1_gamestart_argon1'), row(5, 'eod_host_only'), row(6)]
        taken, refused = customstarts.lobby_picks(rows, 1, allowed)
        self.assertEqual(taken, {2: 'eod_lostfish', 3: 'eod_honest_businessman', 4: 'x4ep1_gamestart_argon1'})
        self.assertEqual(len(refused), 1)
        self.assertIn('player 5', refused[0])
        self.assertEqual(customstarts.lobby_picks(rows, 1, None)[0], {})   # no table here: none taken
        # the editor cards' reader never takes a pick for a card
        self.assertEqual(customstarts.lobby_cards(rows, 1, {'cards': True}), ({}, []))

    def test_the_page_names_the_picked_start(self):
        view = customstarts.page_view([], 'start:eod_lostfish', customstarts.host_rules({customstarts.SWITCH_ENV: '0'}))
        self.assertEqual((view['start'], view['cards'], view['items']), ('eod_lostfish', False, []))


class SessionTest(Env):
    def test_each_slots_pick_goes_to_new_session_before_the_others_default_and_into_the_key(self):
        kit = SimpleNamespace(gate_dll=None)
        key = netkit.host_session_key(kit, 3, 'coop', BASE)
        netkit.set_slot_starts({2: 'eod_lostfish', 3: 'eod_honest_businessman'})
        self.assertEqual(netkit.slot_starts(), {2: 'eod_lostfish', 3: 'eod_honest_businessman'})
        picked = netkit.host_session_key(kit, 3, 'coop', BASE)
        self.assertNotEqual(key, picked)
        netkit.set_slot_starts({2: 'eod_lostfish', 3: 'x4ep1_gamestart_argon1'})   # a joiner changed its pick
        self.assertNotIn(netkit.host_session_key(kit, 3, 'coop', BASE), (key, picked))
        netkit.set_players_start('eod_galaxy', 'x4ep1_gamestart_argon1')   # a galaxy host start's default for the others
        command = netkit.new_session_command(SimpleNamespace(gate_dll='gate.dll'), 4, 'coop', 'eod_galaxy', self.tmp.name)
        starts = [command[i + 1] for i, a in enumerate(command) if a == '--start']
        self.assertEqual(starts, ['2=eod_lostfish', '3=x4ep1_gamestart_argon1', '4=x4ep1_gamestart_argon1'])
        self.assertEqual(command.count('--omit'), 3)
        # A picked start comes with its story if it has one (27 Dec); player 4 picked nothing
        self.assertEqual(command[command.index('--story-if') + 1], '2,3')
        with self.assertRaises(netkit.KitError):
            netkit.set_slot_starts({1: 'eod_lostfish'})   # the host's own start is the Host form's
        netkit.set_slot_starts({})
        self.assertNotIn(netkit.SLOT_STARTS_ENV, os.environ)
        self.assertNotIn('--story-if', netkit.new_session_command(SimpleNamespace(gate_dll='gate.dll'), 3, 'coop', BASE, self.tmp.name))

    def test_a_session_made_before_picked_starts_had_their_story_is_not_taken_again(self):
        netkit.set_slot_starts({2: 'x4ep1_gamestart_argon1'})
        self.addCleanup(netkit.set_slot_starts, {})
        self.assertIn('-ps', netkit.host_session_key(SimpleNamespace(gate_dll=None), 3, 'coop', BASE))   # '-p' + the picks before


class HostFormSlotsTest(Env):
    """(2a) The Host form's own start per slot: HOST|...|slots=<k>:<id>,... (nothing new through the lobby)."""

    def test_the_host_request_carries_every_slots_start(self):
        from lockstep.launcher import netplay
        req = netplay.parse_request('HOST|0|3|Game|eod_galaxy|company=own|slots=2:eod_lostfish,3:eod_honest_businessman')
        self.assertEqual((req.start, req.mode, req.slots), ('eod_galaxy', 'factions', '2:eod_lostfish,3:eod_honest_businessman'))
        req = netplay.parse_request('HOST|0|3|Game|x4ep1_gamestart_terran1|slots=2:host,3:eod_lostfish|others=eod_lostfish')
        self.assertEqual((req.slots, req.others), ('2:host,3:eod_lostfish', 'eod_lostfish'))
        self.assertIn('slots=2:host', netplay.describe(req))

    def test_three_slots_three_different_mod_starts_and_the_same_start_twice(self):
        from lockstep.launcher import hoststarts
        host = hoststarts.find(ROWS, 'eod_lostfish')
        self.assertEqual(hoststarts.slot_starts(ROWS, host, '2:eod_honest_businessman,3:x4ep1_gamestart_argon1'),
                         {2: 'eod_honest_businessman', 3: 'x4ep1_gamestart_argon1'})
        self.assertEqual(hoststarts.slot_starts(ROWS, host, '2:host,3:eod_lostfish'), {2: 'eod_lostfish', 3: 'eod_lostfish'})
        base = hoststarts.find(ROWS, BASE)
        self.assertEqual(hoststarts.slot_starts(ROWS, base, '2:host,3:eod_lostfish'), {3: 'eod_lostfish'})
        self.assertEqual(hoststarts.slot_starts(ROWS, base, '2:host', others_named=True), {2: BASE})
        self.assertEqual(hoststarts.slot_starts(ROWS, base, f'2:{BASE},3:eod_lostfish'), {3: 'eod_lostfish'})
        self.assertEqual(hoststarts.slot_starts(ROWS, base, f'2:{BASE}', others_named=True), {2: BASE})
        for bad in ('2:eod_host_only', '2:eod_far', '9:eod_lostfish', '2:nope'):
            with self.assertRaises(ValueError):
                hoststarts.slot_starts(ROWS, base, bad)

    def test_the_hosts_own_start_by_its_name_keeps_the_players_story(self):
        # an entry leaves the slot out of new-session's --story: that player had the ship and no story of its own
        from lockstep.launcher import hoststarts, netplay
        story = [{**row, 'story': row['id'] == BASE} for row in ROWS]
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.host_starts = SimpleNamespace(wait=lambda t=0: story, refused={})
        flow.log = lambda line: None
        flow.default_start = lambda: BASE
        made = {}
        for text in ('', '2:host', f'2:{BASE}'):
            start, own = flow.host_start(BASE, '', text)
            command = netkit.new_session_command(SimpleNamespace(gate_dll='gate.dll'), 2, 'factions', start, self.tmp.name,
                                                 story=own)
            self.assertEqual(command[command.index('--story') + 1], '2', text)
            made[text] = (command, netkit.host_session_key(SimpleNamespace(gate_dll=None), 2, 'factions', start))
        self.assertEqual(made[f'2:{BASE}'], made[''])
        self.assertEqual(made['2:host'], made[''])
        self.assertTrue(hoststarts.find(story, BASE)['story'])

    def test_the_hosts_slots_are_made_and_kept_apart(self):
        from lockstep.launcher import netplay
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.host_starts = SimpleNamespace(wait=lambda t=0: ROWS, refused={})
        flow.log = lambda line: None
        flow.default_start = lambda: BASE
        start, _ = flow.host_start('eod_lostfish', '', '2:eod_honest_businessman,3:eod_lostfish')
        self.assertEqual(start, 'eod_lostfish')
        self.assertEqual(netkit.slot_starts(), {2: 'eod_honest_businessman', 3: 'eod_lostfish'})
        command = netkit.new_session_command(SimpleNamespace(gate_dll='gate.dll'), 4, 'factions', start, self.tmp.name)
        starts = [command[i + 1] for i, a in enumerate(command) if a == '--start']
        self.assertEqual(starts[:2], ['2=eod_honest_businessman', '3=eod_lostfish'])
        key = netkit.host_session_key(SimpleNamespace(gate_dll=None), 4, 'factions', start)
        flow.host_start('eod_lostfish', '', '2:eod_lostfish,3:eod_lostfish')
        self.assertNotEqual(netkit.host_session_key(SimpleNamespace(gate_dll=None), 4, 'factions', start), key)
        with self.assertRaises(netplay.JobFailed):
            flow.host_start('eod_lostfish', '', '2:eod_far')
        flow.host_start(BASE, '', '')   # the next game without rows: none left over
        self.assertEqual(netkit.slot_starts(), {})


class RoundTest(Env):
    def host(self):
        job = nethost.HostJob.__new__(nethost.HostJob)
        self.log, self.calls = [], []
        backend = SimpleNamespace(work_folder=lambda: Path(self.tmp.name),
                                  install_session=lambda files, *a, **k: self.calls.append(('install', files)))
        job.flow = SimpleNamespace(log=self.log.append, backend=backend, host_starts=SimpleNamespace(wait=lambda t=0: ROWS))
        job.cards_here = True
        job.host_slot = 1
        job.base_start = BASE
        job.show = lambda *a, **k: None
        job.check = job.wanted = lambda: None
        job.session_progress = lambda done: None
        job.session_files = lambda legacy: (self.calls.append(('made', netkit.slot_starts())), 'FILES')[1]
        job.fingerprint = lambda files: {'f': files}
        job.upload = lambda master, game, files: self.calls.append(('upload', files))
        return job, {'master': SimpleNamespace(lobby=lambda *a, **k: {'stamp': 9}), 'game_id': 'g', 'host_ticket': 't'}

    def test_three_players_three_starts_then_a_changed_pick_then_none_changed(self):
        job, game = self.host()
        lobby_host = SimpleNamespace(prepared=None)
        answer = {'stamp': 5, 'players': [row(1, host=True), row(2, 'eod_lostfish'), row(3, 'eod_honest_businessman')]}
        self.assertTrue(job.card_round(game, lobby_host, answer))
        self.assertEqual(self.calls[0], ('made', {2: 'eod_lostfish', 3: 'eod_honest_businessman'}))
        self.assertTrue(any('player 2: the start Lost Fish' in line for line in self.log))
        self.assertFalse(job.card_round(game, lobby_host, dict(answer, stamp=10)))   # the rows after it: start as asked
        changed = {'stamp': 11, 'players': [row(1, host=True), row(2, 'x4ep1_gamestart_argon1'), row(3, 'eod_honest_businessman')]}
        self.assertTrue(job.card_round(game, lobby_host, changed))   # player 2 changed its pick: made again
        self.assertEqual(self.calls[-3], ('made', {2: 'x4ep1_gamestart_argon1', 3: 'eod_honest_businessman'}))
        self.assertFalse(job.card_round(game, lobby_host, dict(changed, stamp=12)))

    def test_a_start_the_host_does_not_give_and_the_hosts_own_start_change_nothing(self):
        job, game = self.host()
        answer = {'stamp': 5, 'players': [row(1, host=True), row(2, 'eod_far'), row(3, BASE)]}
        self.assertFalse(job.card_round(game, SimpleNamespace(prepared=None), answer))
        self.assertEqual(self.calls, [])
        self.assertTrue(any('eod_far picked by player 2' in line for line in self.log))

    def test_no_picks_and_no_switch_start_as_asked(self):
        job, game = self.host()
        self.assertFalse(job.card_round(game, SimpleNamespace(), {'stamp': 1, 'players': [row(1, host=True), row(2)]}))
        self.assertFalse(job.card_round(dict(game, continued=True), SimpleNamespace(),
                                        {'stamp': 1, 'players': [row(2, 'eod_lostfish')]}))


class JoinerTest(Env):
    def joiner(self, error=None):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        self.log, self.sent = [], []
        job.flow = SimpleNamespace(log=self.log.append, net={'masterclient': masterclient})
        job.ready_sent = True

        def ready(game_id, ticket, page=False, card=None):
            self.sent.append(card)
            if error:
                raise error
        return job, {'master': SimpleNamespace(ready=ready), 'game_id': 'g', 'ticket': 't'}

    def test_a_changed_pick_is_said_ready_again_and_none_takes_it_back(self):
        job, game = self.joiner()
        os.environ[customstarts.MY_CARD_ENV] = 'start:eod_lostfish'
        job.send_pick(game)
        os.environ.pop(customstarts.MY_CARD_ENV)
        job.send_pick(game)
        self.assertEqual(self.sent[0]['start'], 'eod_lostfish')
        self.assertIs(self.sent[1], masterclient.NO_CARD)
        self.assertIsNone(job.start_sent)

    def test_a_late_pick_says_what_this_player_plays(self):
        job, game = self.joiner(masterclient.MasterError('state', 'a custom start card is chosen before the start', 409))
        job.start_sent = 'eod_honest_businessman'
        os.environ[customstarts.MY_CARD_ENV] = 'start:eod_lostfish'
        job.send_pick(game)
        self.assertEqual(game['card_note'], "The host has started preparing: your start is 'eod_honest_businessman' "
                                            "(the one picked before).")

    def test_not_ready_yet_sends_nothing(self):
        job, game = self.joiner()
        job.ready_sent = False
        job.send_pick(game)
        self.assertEqual(self.sent, [])


if __name__ == '__main__':
    unittest.main()
