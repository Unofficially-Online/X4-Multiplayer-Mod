"""Saved multiplayer games and their continue (src/lockstep/launcher/savedgames.py; saves.py's names and game, the
CONTINUE request, the slot match at the master and the LAN host, the stand-in of a missing player).
Synthetic: sidecars, log rows and lobby rows written here; no X4, no network."""
import errno
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import lobby, milestone, nethost, netkit, netlan, netplay, saves, savedgames, session  # noqa: E402
from lockstep.master import games as master_games  # noqa: E402


def write_save(runs, run, kind, name, tick, names=None, game=None, players=2, mode='coop', collected='2026-12-01 10:00:00',
               start='x4ep1_gamestart_discover', body=None, open_slots=(), release=None):
    """A save and its sidecar as saves.Collector writes them, in runs/<run>/saves[/player|/milestones]."""
    folder = Path(runs) / run / 'saves'
    if kind == 'player':
        folder = folder / 'player'
    elif kind == 'milestone':
        folder = folder / 'milestones'
    folder.mkdir(parents=True, exist_ok=True)
    body = body or f'{run} {name} {tick}'.encode()
    save = folder / f'{name}.xml.gz'
    save.write_bytes(body)
    data = {'format': saves.SIDECAR_FORMAT, 'kind': kind, 'name': name, 'tick': tick, 'file': save.name,
            'sha256': hashlib.sha256(body).hexdigest(), 'names': names or {}, 'collected': collected,
            'session': {'players': players, 'mode': mode, 'base_start': start}, 'recipe': {'open': list(open_slots)},
            'save_name': name.rsplit('-t', 1)[0] if kind == 'player' else None, 'title': 'Chapter 1' if kind == 'milestone' else None}
    if game is not None:
        data['game'] = game
    if release is not None:
        data['release'] = release
    (folder / f'{name}.json').write_text(json.dumps(data))
    return save


class SavedGamesTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.runs = Path(self.dir.name) / 'runs'

    def test_a_game_is_its_line_of_saves_newest_first_with_its_players_names(self):
        game = {'id': 'a' * 16, 'name': 'Friday coop', 'played_ticks': 108000, 'tick_hz': 30}
        write_save(self.runs, 'r1', 'periodic', 'c1-t18000', 18000, {'1': 'Ana', '2': 'Tobi'}, game, collected='2026-12-01 10:00:00')
        newest = write_save(self.runs, 'r2', 'player', 'Before_the_gate-t9000', 9000, {'1': 'Ana', '2': 'Tobi'},
                            dict(game, played_ticks=126000), collected='2026-12-01 11:00:00')
        write_save(self.runs, 'r3', 'periodic', 'c1-t600', 600, {}, {'id': 'b' * 16, 'name': '', 'played_ticks': 600, 'tick_hz': 30},
                   collected='2026-11-30 09:00:00', mode='factions', players=3)
        listed = savedgames.games(self.runs)
        self.assertEqual([g['id'] for g in listed], ['a' * 16, 'b' * 16])
        self.assertEqual([s['label'] for s in listed[0]['saves']], ['Before_the_gate', 'Autosave'])
        self.assertEqual(listed[0]['newest']['save'], newest)
        rows = savedgames.page_rows(self.runs)
        self.assertEqual(rows[0]['name'], 'Friday coop')
        self.assertEqual((rows[0]['names'], rows[0]['played'], rows[0]['mode'], rows[0]['saves']), ('Ana, Tobi', '1:10', 'coop', 2))
        self.assertEqual(rows[0]['id'], hashlib.sha256(newest.read_bytes()).hexdigest()[:16])
        self.assertEqual((rows[1]['name'], rows[1]['names'], rows[1]['mode']), ('Autosave', 'Player 1, Player 2, Player 3', 'factions'))
        self.assertEqual(savedgames.find(self.runs, rows[0]['id'])['save'], newest)
        self.assertIsNone(savedgames.find(self.runs, 'f' * 16))
        self.assertIsNone(savedgames.find(self.runs, 'not an id'))

    def test_every_save_of_a_game_is_offered_newest_first_and_any_one_can_be_continued(self):
        game = {'id': 'a' * 16, 'name': 'Friday coop', 'played_ticks': 0, 'tick_hz': 30}
        names = {'1': 'Ana', '2': 'Tobi'}
        milestone_save = write_save(self.runs, 'r1', 'milestone', 'story-M1-slot2', 4000, names, dict(game, played_ticks=4000),
                                    collected='2026-12-01 20:05:00')
        write_save(self.runs, 'r1', 'periodic', 'c1-t18000', 18000, names, dict(game, played_ticks=18000),
                   collected='2026-12-01 20:30:00')
        named = write_save(self.runs, 'r1', 'player', 'Before_the_gate-t25000', 25000, names, dict(game, played_ticks=25000),
                           collected='2026-12-01 20:34:00')
        older = write_save(self.runs, 'r2', 'periodic', 'c1-t9000', 9000, {'1': 'Ana', '2': 'Lior'},
                           dict(game, played_ticks=36000), collected='2026-12-02 21:30:00')
        newest = write_save(self.runs, 'r2', 'periodic', 'c1-t18000', 18000, {'1': 'Ana', '2': 'Lior'},
                            dict(game, played_ticks=45000), collected='2026-12-02 21:40:00')
        now = time.mktime(time.strptime('2026-12-02 23:00:00', '%Y-%m-%d %H:%M:%S'))
        rows = savedgames.page_rows(self.runs, now=now)
        self.assertEqual(len(rows), 1)
        row = rows[0]
        sha = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()[:16]   # noqa: E731
        self.assertEqual((row['id'], row['game'], row['saves'], row['when']), (sha(newest), 'a' * 16, 5, 'Today 9:40 PM'))
        listed = row['list']
        self.assertEqual([s['id'] for s in listed][:2], [sha(newest), sha(older)])
        self.assertEqual([(s['kind'], s['save'], s['played'], s['when']) for s in listed],
                         [('periodic', 'Autosave', '0:25', 'Today 9:40 PM'), ('periodic', 'Autosave', '0:20', 'Today 9:30 PM'),
                          ('player', 'Before_the_gate', '0:13', 'Yesterday 8:34 PM'),
                          ('periodic', 'Autosave', '0:10', 'Yesterday 8:30 PM'),
                          ('milestone', 'Chapter 1', '0:02', 'Yesterday 8:05 PM')])
        self.assertEqual((listed[0]['names'], listed[2]['names'], listed[2]['date']), ('Ana, Lior', 'Ana, Tobi', '2026-12-01 20:34'))
        self.assertEqual(len(savedgames.page_rows(self.runs, saves_limit=2)[0]['list']), 2)   # the state carries the newest
        # any listed save is continued as itself; the game's id is its newest save (host --continue GAME_ID)
        self.assertEqual(savedgames.find(self.runs, sha(older))['save'], older)
        self.assertEqual(savedgames.find(self.runs, sha(named))['save'], named)
        self.assertEqual(savedgames.find(self.runs, sha(milestone_save))['kind'], 'milestone')
        self.assertEqual(savedgames.find(self.runs, 'a' * 16)['save'], newest)
        self.assertEqual(savedgames.slot_keys(savedgames.find(self.runs, sha(named))), {'2': savedgames.name_key('Tobi')})
        self.assertEqual(savedgames.slot_keys(savedgames.find(self.runs, sha(older))), {'2': savedgames.name_key('Lior')})
        self.assertEqual(savedgames.game_of(self.runs, sha(named))['id'], 'a' * 16)
        self.assertEqual(savedgames.game_of(self.runs, 'a' * 16)['id'], 'a' * 16)
        self.assertIsNone(savedgames.game_of(self.runs, 'f' * 16))

    def test_two_games_of_one_name_newest_first_each_with_its_own_saves(self):
        """3 Dec: tonight's "X4 game" (an autosave and a named save) above the "X4 game" of 1 Dec, each with its start,
        company and time (the player continued the 1 Dec one when tonight's was missing from the page's list)."""
        tonight = {'id': 'e534818231f7ac3e', 'name': 'X4 game', 'played_ticks': 18000, 'tick_hz': 30}
        before = {'id': 'cf1bfe4569293e33', 'name': 'X4 game', 'played_ticks': 36000, 'tick_hz': 30}
        write_save(self.runs, '20261201-190132-lobby1', 'periodic', 'c1-t36000', 36000, game=before, mode='factions',
                   start='x4ep1_gamestart_terran1', collected='2026-12-01 19:33:25')
        write_save(self.runs, '20261201-190132-lobby1', 'milestone', 'terran_cadet-M1-slot2', 7518,
                   game=dict(before, played_ticks=7518), mode='factions', start='x4ep1_gamestart_terran1',
                   collected='2026-12-01 19:16:31')
        write_save(self.runs, '20261203-114533-lobby1', 'periodic', 'c1-t18000', 18000, game=tonight,
                   start='x4ep1_gamestart_terran1', collected='2026-12-03 11:59:12')
        write_save(self.runs, '20261203-114533-lobby1', 'player', 'The_Void-t32852', 32852,
                   game=dict(tonight, played_ticks=32852), start='x4ep1_gamestart_terran1', collected='2026-12-03 12:08:30')
        now = time.mktime(time.strptime('2026-12-03 12:11:00', '%Y-%m-%d %H:%M:%S'))
        rows = savedgames.page_rows(self.runs, now=now)
        self.assertEqual([(r['name'], r['game'], r['mode'], r['when'], r['saves']) for r in rows],
                         [('X4 game', 'e534818231f7ac3e', 'coop', 'Today 12:08 PM', 2),
                          ('X4 game', 'cf1bfe4569293e33', 'factions', '1 Dec 7:33 PM', 2)])
        self.assertEqual([(s['kind'], s['save']) for s in rows[0]['list']], [('player', 'The_Void'), ('periodic', 'Autosave')])
        self.assertEqual([s['kind'] for s in rows[1]['list']], ['periodic', 'milestone'])

    def test_when_a_save_was_made_in_words(self):
        now = time.mktime(time.strptime('2026-12-03 12:00:00', '%Y-%m-%d %H:%M:%S'))
        at = lambda text: time.mktime(time.strptime(text, '%Y-%m-%d %H:%M'))   # noqa: E731
        self.assertEqual(savedgames.when_text(at('2026-12-03 00:05'), now), 'Today 12:05 AM')
        self.assertEqual(savedgames.when_text(at('2026-12-02 23:59'), now), 'Yesterday 11:59 PM')
        self.assertEqual(savedgames.when_text(at('2026-12-01 19:33'), now), '1 Dec 7:33 PM')
        self.assertEqual(savedgames.when_text(at('2025-11-28 08:00'), now), '28 Nov 2025 8:00 AM')

    def test_a_save_of_a_game_with_a_drop_in_slot_is_listed_with_the_players_who_played(self):
        """10 Dec: the owner's 2 h 28 min game (2 players, slot 3 open for a drop-in that nobody joined) was not listed
        at all. Its saves are listed as the game of the players who played; slot 3 is 'left_out' (milestone.left_out_slots;
        a continue with players=3|open=3 has it open again). A slot that was joined is an ordinary one."""
        rows = {'1': {'player': '0000000000015416', 'ship': '000000000001540e', 'chat': None},
                '2': {'player': '000000000016f8f6', 'ship': '0000000000044871', 'chat': 'Bea'},
                '3': {'player': None, 'ship': '000000000016f31d', 'chat': None}}
        save = write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600, names={'2': 'Bea', '3': 'Old'}, open_slots=(3,), players=3)
        sidecar = save.with_name('c1-t600.json')
        data = json.loads(sidecar.read_text())
        sidecar.write_text(json.dumps(dict(data, slots=rows)))
        listed = savedgames.scan(self.runs)
        self.assertEqual([(e['players'], e['left_out'], e['names']) for e in listed], [(2, [3], {2: 'Bea'})])
        rows['3']['player'] = '00000000001604aa'   # it was joined: a three-player game
        sidecar.write_text(json.dumps(dict(data, slots=rows)))
        self.assertEqual([(e['players'], e['left_out']) for e in savedgames.scan(self.runs)], [(3, [])])

    def test_what_cannot_be_continued_is_not_listed(self):
        gone = write_save(self.runs, 'r2', 'periodic', 'c1-t900', 900)
        gone.unlink()                                                                     # its file deleted
        (self.runs / 'r3/saves').mkdir(parents=True)
        (self.runs / 'r3/saves/c1-t5.json').write_text('{"format": "other"}')
        self.assertEqual(savedgames.scan(self.runs), [])
        self.assertEqual(savedgames.page_rows(Path(self.dir.name) / 'nowhere'), [])

    def test_an_older_save_without_a_game_is_a_game_of_its_run(self):
        write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600)
        write_save(self.runs, 'r1', 'periodic', 'c1-t1200', 1200, collected='2026-12-01 10:10:00')
        listed = savedgames.games(self.runs)
        self.assertEqual(len(listed), 1)
        self.assertEqual(listed[0]['id'], 'run-r1')
        self.assertEqual(savedgames.slot_keys(listed[0]['newest']), {})   # no names: the slots go in join order

    def test_each_game_keeps_its_newest_autosaves_and_every_named_save(self):
        game = {'id': 'c' * 16, 'name': 'g', 'played_ticks': 0, 'tick_hz': 30}
        for i in range(5):
            write_save(self.runs, f'r{i}', 'periodic', f'c1-t{600 * (i + 1)}', 600 * (i + 1), game=game,
                       collected=f'2026-12-01 10:0{i}:00')
        write_save(self.runs, 'r0', 'player', 'mine-t100', 100, game=game, collected='2026-11-01 10:00:00')
        log = []
        self.assertEqual(savedgames.tidy(self.runs, keep=3, log=log.append), 2)
        kinds = sorted((s['kind'], s['tick']) for s in savedgames.scan(self.runs))
        self.assertEqual(kinds, [('periodic', 1800), ('periodic', 2400), ('periodic', 3000), ('player', 100)])
        self.assertIn('2 older autosave(s) deleted', log[0])

    def test_the_autosave_of_another_release_a_game_goes_on_from_is_kept(self):
        """29 Dec: a game of 0.29.5.6 gone on with in a newer release, whose saves 0.29.5.6 does not open, lost every
        autosave it could go back to with the third new one."""
        game = {'id': 'c' * 16, 'name': 'g', 'played_ticks': 0, 'tick_hz': 30}
        for older in (None, 'one', 7):   # 0.29.5.6's records name no release
            with self.subTest(older=older):
                runs = self.runs / f'of-{older}'
                old = [write_save(runs, 'old', 'periodic', f'c1-t{600 * i}', 600 * i, game=game, release=older,
                                  collected=f'2026-12-01 10:{i:02d}:00') for i in (1, 2, 3)]
                sidecar, body, log = milestone.sidecar_of(old[2]), old[2].read_bytes(), []
                before = json.loads(sidecar.read_text())
                self.assertFalse(savedgames.keep_start(old[2], log.append, release=''))   # not known who runs
                self.assertTrue(savedgames.keep_start(old[2], log.append, release='two'))
                self.assertFalse(savedgames.keep_start(old[2], log.append, release='two'))   # it is a named one now
                self.assertEqual(len(log), 1)
                after = json.loads(sidecar.read_text())
                self.assertEqual({k: v for k, v in after.items() if before.get(k) != v},
                                 {'kind': 'player', 'save_name': 'Before the update', 'save_file': 'before-update'})
                self.assertEqual(old[2].read_bytes(), body)
                row = savedgames.save_row(savedgames.entry(sidecar))
                self.assertEqual((row['kind'], row['save'], row['by']), ('player', 'Before the update', ''))
                for i in range(4, 9):
                    write_save(runs, 'new', 'periodic', f'c1-t{600 * i}', 600 * i, game=game, release='two',
                               collected=f'2026-12-01 10:{i:02d}:00')
                self.assertEqual(savedgames.tidy(runs, log=log.append), 4)
                self.assertEqual(sorted((s['kind'], s['tick'] // 600) for s in savedgames.scan(runs)),
                                 [('periodic', 6), ('periodic', 7), ('periodic', 8), ('player', 3)])

    def test_a_save_that_is_not_another_releases_autosave_is_left_as_it_is(self):
        same = write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600, release='two')
        named = write_save(self.runs, 'r1', 'player', 'mine-t700', 700, release='one')
        chapter = write_save(self.runs, 'r1', 'milestone', 'gs-M1-slot2', 800, release='one')
        other = write_save(self.runs, 'r1', 'periodic', 'c1-t900', 900, release='one')
        other.write_bytes(b'not the file its record notes')
        for save in (same, named, chapter, other):
            before = milestone.sidecar_of(save).read_text()
            self.assertFalse(savedgames.keep_start(save, self.fail, release='two'))
            self.assertEqual(milestone.sidecar_of(save).read_text(), before)
        said = []
        self.assertFalse(savedgames.keep_start(self.runs / 'r1/saves/none.xml.gz', said.append, release='two'))
        self.assertIn('could not be marked', said[0])

    def test_a_continue_keeps_the_save_it_begins_with(self):
        save = write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600, release='one')
        kit = mock.Mock(gate_dll=save, sessions=Path(self.dir.name) / 'sessions')
        seen = []

        def make(*a, **k):
            seen.append(json.loads(milestone.sidecar_of(save).read_text())['kind'])
            raise netkit.KitError('enough')
        with mock.patch.object(netkit, 'make_milestone_session', make), mock.patch.object(saves, 'own_release', lambda: 'two'):
            with self.assertRaisesRegex(netkit.KitError, 'enough'):
                netkit.milestone_session(kit, save, 2, log=lambda *_: None)
        self.assertEqual(seen, ['player'])

    def test_a_full_disk_stops_no_continue_and_harms_no_record(self):
        save = write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600, release='one')
        before, log = milestone.sidecar_of(save).read_text(), []
        kit = mock.Mock(gate_dll=save, sessions=Path(self.dir.name) / 'sessions')

        def full(_fd):
            raise OSError(errno.ENOSPC, 'No space left on device')

        def make(*a, **k):
            raise netkit.KitError('it went on')
        with mock.patch.object(saves.os, 'fsync', full), mock.patch.object(saves, 'own_release', lambda: 'two'), \
                mock.patch.object(netkit, 'make_milestone_session', make):
            with self.assertRaisesRegex(netkit.KitError, 'it went on'):
                netkit.milestone_session(kit, save, 2, log=log.append)
        self.assertEqual(milestone.sidecar_of(save).read_text(), before)
        self.assertIn('could not be marked to be kept', log[0])
        self.assertEqual([s['kind'] for s in savedgames.scan(self.runs)], ['periodic'])

    def test_two_saves_kept_under_the_same_name_are_two_saves(self):
        game = {'id': 'c' * 16, 'name': 'g', 'played_ticks': 0, 'tick_hz': 30}
        named = write_save(self.runs, 'r0', 'player', 'Before the update-t300', 300, game=game)   # a player's own of that name
        made = [write_save(self.runs, f'r{i}', 'periodic', f'c1-t{600 * i}', 600 * i, game=game) for i in (1, 2)]
        for save in made:
            self.assertTrue(savedgames.keep_start(save, lambda text: None, release='two'))
        listed = savedgames.games(self.runs)[0]['saves']
        self.assertEqual([(s['label'], s['save']) for s in listed], [('Before the update', save) for save in (made[1], made[0], named)])
        for s in listed:
            self.assertEqual(savedgames.find(self.runs, s['id'])['save'], s['save'])

    def test_a_save_names_the_release_that_made_it(self):
        kit = Path(self.dir.name) / 'kit'
        (kit / 'repo').mkdir(parents=True)
        with mock.patch.object(netkit.session, 'ROOT', kit / 'repo'):
            self.assertEqual(saves.own_release(), 'checkout')                                 # no kit around it
            (kit / 'release.json').write_text('{"release": "0123456789ab-ba9876543210"}')
            self.assertEqual(saves.own_release(), '0123456789ab-ba9876543210')
            keeper = saves.Collector(self.runs / 'r1/saves', log=lambda text: None)
            (kit / 'release.json').write_text('{"rel')
            self.assertEqual(saves.own_release(), '')
        record = keeper.sidecar('periodic', 'c1-t600', 'periodic-t600', 1, 600, 'c1-t600.xml.gz', 'ab' * 32, 5, True)
        self.assertEqual(record['release'], '0123456789ab-ba9876543210')

    def test_a_name_is_known_again_as_the_game_wrote_it(self):
        """The game leaves some characters out of a name, so the save has it without them (soak, 27 Dec: a player with
        a parenthesis waited for the host's Allow at every Continue)."""
        for typed, saved in (('Ben (north)', 'Ben north'), ('Ben: the *best*', 'Ben the best'), ('[ABC] Ben', 'ABC Ben'), ('Ben ( ) K', 'Ben K'),
                             ('<Ben>', 'Ben'), ('Ben (north) (2)', 'Ben north')):
            self.assertEqual(savedgames.name_key(typed), savedgames.name_key(saved), typed)
        self.assertNotEqual(savedgames.name_key('Ben (north)'), savedgames.name_key('Ben'))
        self.assertIsNone(savedgames.name_key('()'))
        players = [{'slot': 1, 'host': True, 'name': 'Ana'}, {'slot': 2, 'name': 'Ben (north)'}]
        self.assertEqual(nethost.takeover_rows(players, {2: 'Ben north'}, set()), [])
        self.assertEqual(savedgames.own_slot({'names': {1: 'Ana', 2: 'Ben north'}, 'players': 2}, 'Ben (north)'), (2, 'name'))

    def test_the_characters_left_out_are_the_games(self):
        core = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_chat_core.lua').read_text(encoding='utf-8')
        listed = re.search(r'local NAME_OUT=\{([^\n]*)\}\n', core).group(1)
        self.assertEqual({int(code, 16) for code in re.findall(r'\[(0x[0-9a-f]+)\]=true', listed)}, set(savedgames.NOT_IN_GAME_NAMES))

    def test_name_keys_ignore_case_and_spaces_and_name_no_one(self):
        self.assertEqual(savedgames.name_key(' Tobi '), savedgames.name_key('tobi'))
        self.assertNotEqual(savedgames.name_key('Tobi'), savedgames.name_key('Ana'))
        self.assertIsNone(savedgames.name_key(''))
        key = savedgames.name_key('Tobi')
        self.assertRegex(key, r'^[0-9a-f]{32}$')
        self.assertNotIn('tobi', key)
        e = {'names': {1: 'Ana', 2: 'Tobi', 3: 'Lior'}}
        self.assertEqual(savedgames.slot_keys(e), {'2': key, '3': savedgames.name_key('Lior')})   # slot 1 is the host's
        # hostslot: a game continued by its player 2 registers slot 1's player and leaves out its own
        self.assertEqual(savedgames.slot_keys(e, host_slot=2), {'1': savedgames.name_key('Ana'), '3': savedgames.name_key('Lior')})

    def test_whoever_continues_plays_its_own_slot(self):
        """hostslot (7 Dec, the user: saves did not work for players other than the host): the PC that continues plays the
        player it was: the slot its sidecar records, else the one slot of its chat name (an older save), else player 1."""
        e = {'players': 3, 'names': {1: 'Ana', 2: 'Tobi', 3: 'Lior'}, 'own_slot': None}
        self.assertEqual(savedgames.own_slot(e, 'tobi'), (2, 'name'))
        self.assertEqual(savedgames.own_slot(e, 'Mira'), (1, 'host'))
        self.assertEqual(savedgames.own_slot(e, ''), (1, 'host'))
        self.assertEqual(savedgames.own_slot(dict(e, own_slot=3), 'tobi'), (3, 'saved'))   # the record wins over the name
        self.assertEqual(savedgames.own_slot(dict(e, own_slot=5), ''), (1, 'host'))         # not a slot of that game
        self.assertEqual(savedgames.own_slot({'players': 2, 'names': {1: 'Ana', 2: 'ana'}}, 'Ana'), (1, 'host'))   # two

    def test_the_continue_note_says_who_you_play_and_what_happens_to_the_others(self):
        """The coordinator, 7 Dec: the Continue page says plainly who this PC plays, that a player missing at the start stays
        parked for that session and cannot join once it runs."""
        note = savedgames.match_note({1: 'Ana', 2: 'Tobi'}, '', 2, 2)
        self.assertTrue(note.startswith('You play player 2 (Tobi): your own ship and missions, where you were. Ana joins in '
                                        'the lobby to play their own. Players not in the lobby when you start stay parked'), note)
        self.assertIn('cannot join once it runs', note)
        self.assertTrue(savedgames.match_note({1: 'Ana', 2: 'Tobi'}, 'Ana', 2).startswith('You play player 1 (Ana): '))
        self.assertTrue(savedgames.match_note({1: 'Ana', 2: 'Tobi'}, 'Tobi', 2).startswith('You play player 2 (Tobi): '))
        # the page counts the slots by the commas between the names
        self.assertEqual(savedgames.players_text({'names': {1: 'Smith, Ann', 2: ',', 4: 'Tobi'}, 'players': 4}),
                         'Smith Ann, Player 2, Player 3, Tobi')
        far = {1: 'Ana', 2: '\u73a9\u5bb6', 3: '\u041e\u043b\u044f', 4: 'Tobi\U0001f680'}   # X4 draws no letter of player 2's name
        self.assertIn('\u73a9\u5bb6 (player 2), \u041e\u043b\u044f, Tobi\U0001f680 join', savedgames.match_note(far, 'Ana', 4))
        self.assertTrue(savedgames.match_note({}, '', 3, 3).startswith('You play player 3: your own ship and missions, where you '
                                                                       'were. Player 1, Player 2 join in the lobby'))
        from lockstep.launcher import saves
        self.assertEqual(saves.game_of({}, {'name': 'x', 'slot': 2})['slot'], 2)
        self.assertNotIn('slot', saves.game_of({}, {'name': 'x'}))

    def test_who_sat_in_which_slot_and_when(self):
        """names-1 (10 Dec, the owner: show in saves which slots people were in): each slot's name in the newest save that
        names it and when; this PC's own slot; an older save without names: unknown. The CLI and the page say it."""
        game = {'id': 'ab' * 8, 'name': 'Coop', 'slot': 2}
        write_save(self.runs, 'r1', 'periodic', 'c1-t600', 600, names={'1': 'PlayerOne', '2': 'PlayerTwo', '3': 'PlayerSix'},
                   game=game, players=3, collected='2026-12-01 10:00:00')
        write_save(self.runs, 'r2', 'periodic', 'c1-t1200', 1200, names={'1': 'PlayerOne', '2': 'PlayerTwo'},
                   game=game, players=3, collected='2026-12-03 21:40:00')    # player 3 did not come this time
        now = time.mktime(time.strptime('2026-12-03 23:00:00', '%Y-%m-%d %H:%M:%S'))
        rows = savedgames.page_rows(self.runs, now=now)
        self.assertEqual(rows[0]['slots'], [
            {'slot': 1, 'name': 'PlayerOne', 'when': 'Today 9:40 PM', 'own': False},
            {'slot': 2, 'name': 'PlayerTwo', 'when': 'Today 9:40 PM', 'own': True},
            {'slot': 3, 'name': 'PlayerSix', 'when': '1 Dec 10:00 AM', 'own': False}])
        lines = [savedgames.slot_line(r) for r in rows[0]['slots']]
        self.assertEqual(lines, ['Player 1: PlayerOne, last played today 9:40 PM', 'Player 2: you (PlayerTwo), last played today 9:40 PM',
                                 'Player 3: PlayerSix, last played 1 Dec 10:00 AM'])
        record = savedgames.own_record(self.runs, 'ab' * 8)
        self.assertEqual((record['slot'], record['how']), (2, 'saved'))
        self.assertIsNone(savedgames.own_record(self.runs, 'cd' * 8))             # a game this PC never played
        # an older save without names or own slot: unknown slots; a Continue of it plays player 1
        write_save(self.runs, 'r3', 'periodic', 'c1-t300', 300, game={'id': 'ef' * 8, 'name': 'Old'}, players=2,
                   collected='2026-11-20 10:00:00')
        old = next(r for r in savedgames.page_rows(self.runs, now=now) if r['game'] == 'ef' * 8)
        self.assertEqual([savedgames.slot_line(r) for r in old['slots']], ['Player 1: you', 'Player 2: unknown (an older save)'])
        self.assertEqual(savedgames.own_record(self.runs, 'ef' * 8)['how'], 'host')
        # the name match of an older save without own slot; a name shown with distinct()'s suffix is the same player's
        self.assertEqual(savedgames.name_key('PlayerTwo (2)'), savedgames.name_key('playertwo'))

    def test_the_chat_name_a_profile_kept(self):
        profile = Path(self.dir.name) / 'profile'
        profile.mkdir()
        self.assertEqual(savedgames.profile_chat_name(profile), '')
        (profile / 'uidata.xml').write_text('<uidata><data>\nX4LAN_CHAT_SAVED = {[&quot;name&quot;]=&quot;Tobi \\&quot;T\\&quot;&quot;,}\n'
                                            '</data></uidata>', encoding='utf-8')
        self.assertEqual(savedgames.profile_chat_name(profile), 'Tobi "T"')
        (profile / 'uidata.xml').write_text('<uidata><data>\nX4LAN_CHAT_SAVED = {}\n</data></uidata>', encoding='utf-8')
        self.assertEqual(savedgames.profile_chat_name(profile), '')


class SidecarTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)

    def keeper(self, session, saved_game=None):
        context = {'session': session, 'recipe': {'kind': 'x4ls-play-recipe'}, 'spec': None, 'overlay': 'o'}
        return saves.Collector(self.root / 'run/saves', keep=2, tick_hz=30, log=lambda *_: None, context=context,
                               saved_game=saved_game)

    def periodic(self, keeper, tick=600):
        folder = self.root / 'profile/save'
        (folder / 'mpsave').mkdir(parents=True, exist_ok=True)
        body = b'world'
        (folder / f'mpsave/s{tick}.xml.gz').write_bytes(body)
        for slot, chat in ((1, 'Ana'), (2, 'Tobi%20K'), (3, '-')):
            keeper.line(1, f'[X4LAN] NATIVE_GATE SAVE_SLOT name=periodic-t{tick} tick={tick} slot={slot} player=50{slot} ship=100{slot} '
                           f'walking=0 inventory=- research=- active=- chat={chat} at={tick - 25}', folder)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick={tick} file=mpsave/s{tick}.xml.gz bytes={len(body)} '
                       f'sha256={hashlib.sha256(body).hexdigest()} ms=100 at={tick + 1}', folder)
        keeper.poll()
        sidecars = sorted((self.root / 'run/saves').glob(f'*c1-t{tick}.json'))
        self.assertEqual(len(sidecars), 1)
        return json.loads(sidecars[0].read_text())

    def test_a_save_names_its_players_and_a_new_game(self):
        data = self.periodic(self.keeper({'players': 3, 'mode': 'coop'}, {'name': 'Friday coop'}))
        self.assertEqual(data['names'], {'1': 'Ana', '2': 'Tobi K'})   # slot 3 told no name
        self.assertRegex(data['game']['id'], r'^[0-9a-f]{16}$')
        self.assertEqual((data['game']['name'], data['game']['played_ticks'], data['game']['tick_hz']), ('Friday coop', 600, 30))
        self.assertEqual(data['slots']['2']['chat'], 'Tobi K')

    def test_a_continued_sessions_saves_go_on_its_game(self):
        session = {'players': 2, 'mode': 'coop', 'saved_game': {'id': 'd' * 16, 'name': 'Old', 'played_ticks': 54000}}
        data = self.periodic(self.keeper(session))
        self.assertEqual((data['game']['id'], data['game']['name'], data['game']['played_ticks']), ('d' * 16, 'Old', 54600))

    def test_a_continued_session_names_its_game_and_the_time_played(self):
        sidecar = {'sha256': 'e' * 64, 'tick': 900, 'game': {'id': 'f' * 16, 'name': 'Friday coop', 'played_ticks': 54900}}
        self.assertEqual(milestone.saved_game_of(sidecar), {'id': 'f' * 16, 'name': 'Friday coop', 'played_ticks': 54900})
        older = milestone.saved_game_of({'sha256': '1' * 64, 'tick': 900})   # a save of an older build
        self.assertEqual(older, {'id': '1' * 16, 'name': '', 'played_ticks': 900})

    def test_chat_names_from_rows(self):
        self.assertEqual(saves.chat_name('Tobi%20K'), 'Tobi K')
        self.assertIsNone(saves.chat_name('-'))
        self.assertIsNone(saves.chat_name(None))
        self.assertEqual(saves.chat_name('%E2%9C%93ok'), '✓ok')


class EveryPlayersSaveTests(unittest.TestCase):
    """saves-1 (11 Dec, 0.26.5.5: "when they save the game it doesn't show up"): a save pressed by player 2 or 3 is made by
    every client at one step; each PC's launcher keeps its own client's copy under the name the player gave it, its
    Continue list shows it with who saved it, and any of the players can host a Continue of it as its own slot."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)
        self.session = {'players': 3, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_discover',
                        'saved_game': {'id': 'd' * 16, 'name': 'Friday coop', 'played_ticks': 0}}

    def pc(self, slot):
        """The PC of player `slot`: its own runs folder, its X4 is client 1 of its own launcher (a netplay lane)."""
        context = {'session': self.session, 'recipe': {'kind': 'x4ls-play-recipe'}, 'spec': None, 'overlay': 'o'}
        keeper = saves.Collector(self.root / f'pc{slot}/runs/run1/saves', keep=2, tick_hz=30, log=lambda *_: None,
                                 context=context, saved_game={'name': 'Friday coop', 'slot': slot})
        return keeper, self.root / f'pc{slot}/profile/save', self.root / f'pc{slot}/runs'

    def save(self, keeper, folder, name, tick, asked_by, save_file, body):
        (folder / 'mpsave').mkdir(parents=True, exist_ok=True)
        (folder / f'mpsave/s{tick}.xml.gz').write_bytes(body)
        for slot, chat in ((1, 'Ana'), (2, 'Tobi'), (3, 'Cleo')):
            keeper.line(1, f'[X4LAN] NATIVE_GATE SAVE_SLOT name={name}-t{tick} tick={tick} slot={slot} player=50{slot} '
                           f'ship=100{slot} walking=0 inventory=- research=- active=- chat={chat} at={tick - 25}', folder)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name={name}-t{tick} tick={tick} file=mpsave/s{tick}.xml.gz '
                       f'bytes={len(body)} sha256={hashlib.sha256(body).hexdigest()} ms=100 slot={asked_by} save={save_file} '
                       f'at={tick + 2}', folder)
        keeper.poll()

    def test_a_save_by_player_2_and_by_player_3_is_in_every_players_list_and_any_player_can_continue_it(self):
        lists = {}
        for k in (1, 2, 3):
            keeper, folder, runs = self.pc(k)
            # each client's file differs in a few bytes (X4 writes its own player's name): each PC keeps its own copy
            self.save(keeper, folder, 'Our_base', 3000, 2, 'save_001', f'world 3000 pc{k}'.encode())
            self.save(keeper, folder, 'quicksave', 3600, 3, 'quicksave', f'world 3600 pc{k}'.encode())
            self.save(keeper, folder, 'desync', 4200, 1, 'desync', f'world 4200 pc{k}'.encode())
            kept = sorted(p.name for p in (runs / 'run1/saves/player').glob('*.xml.gz'))
            self.assertEqual(kept, ['Friday_coop-Our_base-t3000.xml.gz', 'Friday_coop-desync-t4200.xml.gz',
                                    'Friday_coop-quicksave-t3600.xml.gz'])
            self.assertEqual(list(folder.glob('**/*.xml.gz')), [])   # nothing left in the session profile's save folder
            rows = savedgames.page_rows(runs)
            self.assertEqual(len(rows), 1)
            lists[k] = rows[0]
        for k, row in lists.items():
            self.assertEqual((row['game'], row['slot']), ('d' * 16, k))   # one game; this PC plays its own slot
            self.assertEqual([(s['save'], s['by']) for s in row['list']],
                             [('desync', ''), ('quicksave', 'Cleo'), ('Our_base', 'Tobi')])
            self.assertTrue(all(s['slot'] == k for s in row['list']))
            self.assertIn(f'You play player {k}', row['list'][2]['note'])
            # player k hosts a Continue of player 2's save: the save it finds is its own copy, played as its own slot
            found = savedgames.find(self.root / f'pc{k}/runs', row['list'][2]['id'])
            self.assertEqual((found['label'], found['by'], savedgames.own_slot(found)), ('Our_base', 2, (k, 'saved')))
            self.assertEqual(savedgames.slot_keys(found, host_slot=k),
                             {str(j): savedgames.name_key(n) for j, n in ((1, 'Ana'), (2, 'Tobi'), (3, 'Cleo')) if j != k})

    def test_a_save_by_a_player_without_a_chat_name_says_its_slot(self):
        keeper, folder, runs = self.pc(1)
        (folder / 'mpsave').mkdir(parents=True, exist_ok=True)
        body = b'world'
        (folder / 'mpsave/s900.xml.gz').write_bytes(body)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=test_save_1-t900 tick=900 file=mpsave/s900.xml.gz '
                       f'bytes=5 sha256={hashlib.sha256(body).hexdigest()} ms=100 slot=2 save=save_001 at=902', folder)
        keeper.poll()
        save = savedgames.page_rows(runs)[0]['list'][0]
        self.assertEqual((save['save'], save['by']), ('test_save_1', 'Player 2'))


class RequestTests(unittest.TestCase):
    def test_continue_requests(self):
        request = netplay.parse_request('CONTINUE|1|0123456789abcdef|Friday coop')
        self.assertEqual((request.kind, request.public, request.save, request.name), ('CONTINUE', True, '0123456789abcdef', 'Friday coop'))
        self.assertEqual(netplay.request_text(request), 'CONTINUE|1|0123456789abcdef|Friday coop')
        self.assertEqual(netplay.parse_request('CONTINUE|0|0123456789abcdef').name, '')
        for bad in ('CONTINUE|2|0123456789abcdef|x', 'CONTINUE|0|0123|x', 'CONTINUE|0|0123456789ABCDEF|x', 'CONTINUE'):
            self.assertIsNone(netplay.parse_request(bad), bad)
        self.assertIn('save=0123456789abcdef', netplay.describe(request))
        from lockstep.launcher import steamplay
        helper = steamplay.HelperBackend(None)   # the Steam path: the session is made here, then X4 restarts into it
        self.assertTrue(helper.restart_for(request))
        self.assertIs(helper.handover_job(request), steamplay.ContinueHandOver)

    def test_the_session_config_carries_a_given_chat_name(self):
        overlay = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__('shutil').rmtree(overlay, ignore_errors=True))
        (overlay / 'ui').mkdir()
        (overlay / 'ui/config.lua.append').write_text('X4LAN_CONFIG.port=@X4LANE_PORT@\n')
        text = lobby.session_config(overlay, [], 2, 1, 't' * 32, 2, None, None, '127.0.0.1', chat_name="Tobi's")
        self.assertIn("X4LAN_CONFIG.native_gate_chat_name = 'Tobi\\'s'", text)
        self.assertNotIn('native_gate_chat_name', lobby.session_config(overlay, [], 2, 1, 't' * 32, 2, None, None, '127.0.0.1'))

    def test_the_relay_stands_in_for_missing_players(self):
        o = session.Options(clients=3, overlay=None, snapshot=None, ticks=100, tick_hz=30, play=True, stand_in=(3,))
        command = session.relay_command(o, 47000, 't' * 32, Path('run'))
        self.assertEqual(command[command.index('--stand-in') + 1], '3')
        self.assertNotIn('--stand-in', session.relay_command(session.Options(clients=3, overlay=None, ticks=100, tick_hz=30, play=True),
                                                              47000, 't' * 32, Path('run')))
        self.assertEqual(nethost.missing_slots([{'slot': 1}, {'slot': 3}], 4), (2, 4))


class SlotMatchTests(unittest.TestCase):
    def game(self, keys=None, players_max=3):
        fields = master_games.parse_new_game({'name': 'g', 'public': False, 'release': 'r1', 'players_max': players_max,
                                              'session_sha256': 'a' * 64, 'slot_keys': keys})
        game = master_games.Game(game_id='0' * 16, code='K7QX3FNA', secret='s' * 32, host_ip='1.2.3.4', created=time.time(),
                                 heartbeat=time.monotonic(), changed=threading.Condition(), **fields)
        game.players[1] = master_games.Player(slot=1, ticket='t' * 32, host=True, ip='1.2.3.4', joined=0, seen=0)
        return game

    def take(self, game, slot):
        game.players[slot] = master_games.Player(slot=slot, ticket=str(slot) * 32, host=False, ip='5.6.7.8', joined=0, seen=0)

    def test_a_returning_player_gets_its_own_slot_and_a_newcomer_a_free_one(self):
        tobi, lior = savedgames.name_key('Tobi'), savedgames.name_key('Lior')
        game = self.game({'2': tobi, '3': lior})
        self.assertEqual(game.free_slot(lior), 3)        # Lior's own, though slot 2 is free
        self.take(game, 3)
        self.assertEqual(game.free_slot(savedgames.name_key('Newcomer')), 2)
        self.assertEqual(game.free_slot(lior), 2)        # its own is taken: the first free one
        self.assertEqual(game.free_slot(None), 2)

    def test_old_games_and_hosts_join_in_order(self):
        game = self.game()
        self.assertEqual(game.slot_keys, {})
        self.assertEqual(game.free_slot(savedgames.name_key('Lior')), 2)

    def test_slot_keys_are_checked(self):
        for bad in ({'1': 'a' * 32}, {'4': 'a' * 32}, {'2': 'Tobi'}, ['a' * 32]):
            with self.assertRaises(master_games.BadRequest, msg=str(bad)):
                self.game(bad)

    def test_the_lan_host_gives_the_saved_slot(self):
        host = netlan.GameHost.__new__(netlan.GameHost)
        host.clients, host.players, host.slot_keys = 3, {}, {3: savedgames.name_key('Lior')}
        self.assertEqual(host.slot_for({'name_key': savedgames.name_key('lior')}), 3)
        self.assertEqual(host.slot_for({'name_key': savedgames.name_key('Ana')}), 2)
        self.assertEqual(host.slot_for({}), 2)


class CommandTests(unittest.TestCase):
    """x4ls saved-games (--all, --game, --json) and x4ls host --continue with any save's id."""
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.runs = Path(self.dir.name) / 'runs'
        game = {'id': 'a' * 16, 'name': 'Friday coop', 'played_ticks': 18000, 'tick_hz': 30}
        self.older = write_save(self.runs, 'r1', 'periodic', 'c1-t18000', 18000, {'1': 'Ana', '2': 'Tobi'}, game,
                                collected='2026-12-01 20:00:00')
        self.newest = write_save(self.runs, 'r1', 'player', 'Before_the_gate-t20000', 20000, {'1': 'Ana', '2': 'Tobi'},
                                 dict(game, played_ticks=20000), collected='2026-12-01 20:10:00')
        write_save(self.runs, 'r2', 'periodic', 'c1-t600', 600, game={'id': 'b' * 16, 'name': 'Other', 'played_ticks': 600,
                                                                      'tick_hz': 30}, collected='2026-11-30 09:00:00')

    def run_command(self, *argv):
        from lockstep.launcher import __main__ as x4ls
        import contextlib
        import io
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = x4ls.main(['saved-games', '--runs', str(self.runs), *argv])
        return code, out.getvalue()

    def sha(self, path):
        return hashlib.sha256(path.read_bytes()).hexdigest()[:16]

    def test_one_line_per_game_as_before(self):
        code, text = self.run_command()
        self.assertEqual(code, 0)
        lines = text.splitlines()
        self.assertEqual(len(lines), 2)
        self.assertTrue(lines[0].startswith(self.sha(self.newest) + '  2026-12-01 20:10  Friday coop: Before_the_gate'), lines[0])
        self.assertNotIn(self.sha(self.older), text)

    def test_every_save_with_all_and_one_game_with_game(self):
        code, text = self.run_command('--all')
        self.assertEqual(code, 0)
        self.assertIn('Friday coop: game ' + 'a' * 16, text)
        self.assertIn(f'  {self.sha(self.older)}  2026-12-01 20:00  autosave   played  0:10  Autosave (Ana, Tobi)', text)
        self.assertIn(f'  {self.sha(self.newest)}  2026-12-01 20:10  saved      played  0:11  Before_the_gate (Ana, Tobi)', text)
        self.assertIn('Other: game ' + 'b' * 16, text)
        for wanted in ('a' * 16, self.sha(self.older)):   # the game's id, or the id of any of its saves
            code, text = self.run_command('--game', wanted)
            self.assertEqual(code, 0)
            self.assertIn(self.sha(self.older), text)
            self.assertNotIn('Other', text)
        code, text = self.run_command('--game', 'f' * 16)
        self.assertEqual(code, 1)
        code, text = self.run_command('--game', 'a' * 16, '--json')
        rows = json.loads(text)
        self.assertEqual([s['id'] for s in rows[0]['list']], [self.sha(self.newest), self.sha(self.older)])

    def test_host_continue_takes_any_saves_id(self):
        import argparse
        from lockstep.launcher import netcli
        parser = argparse.ArgumentParser(prog='x4ls')
        netcli.add_parsers(parser.add_subparsers(dest='command'))
        args = parser.parse_args(['host', '--continue', self.sha(self.older), '--name', 'Friday'])
        self.assertEqual(netcli.host_request(args), f'CONTINUE|0|{self.sha(self.older)}|Friday')
        args = parser.parse_args(['host', '--continue', 'a' * 16, '--public'])   # a game's id: its newest save
        self.assertEqual(netcli.host_request(args), 'CONTINUE|1|' + 'a' * 16 + '|')
        self.assertEqual(savedgames.find(self.runs, 'a' * 16)['save'], self.newest)
        with self.assertRaises(SystemExit):
            netcli.host_request(parser.parse_args(['host', '--continue', 'Friday']))


class FlowTests(unittest.TestCase):
    def test_a_continue_of_an_older_save_hosts_that_save_with_its_players_slots(self):
        runs = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__('shutil').rmtree(runs, ignore_errors=True))
        game = {'id': 'a' * 16, 'name': 'Friday', 'played_ticks': 9000, 'tick_hz': 30}
        older = write_save(runs, 'r1', 'periodic', 'c1-t9000', 9000, {'1': 'Ana', '2': 'Tobi'}, game,
                           collected='2026-12-01 20:00:00')
        write_save(runs, 'r2', 'periodic', 'c1-t18000', 18000, {'1': 'Ana', '2': 'Lior'}, dict(game, played_ticks=27000),
                   collected='2026-12-01 21:00:00')
        made = []

        class Backend(netplay.Backend):
            def saved_games_folder(self):
                return runs

            def continue_session(self, saved, progress, cancelled):
                made.append(saved)
                return 'files'

        flow = netplay.Flow.__new__(netplay.Flow)
        flow.backend, flow.state, flow.log = Backend(), netplay.State(), lambda *_: None
        flow.job, flow.config = None, netplay.FlowConfig(kit=None, release='r')   # not the flow's job: its page lines are not shown
        older_id = hashlib.sha256(older.read_bytes()).hexdigest()[:16]
        job = nethost.HostJob(flow, netplay.parse_request(f'CONTINUE|0|{older_id}|'))
        job.progress = lambda *_: None
        self.assertEqual(job.prepare_continue(), 'files')
        self.assertEqual(made[0]['save'], older)                                  # the save asked for, not the newest
        self.assertEqual(job.slot_keys(), {'2': savedgames.name_key('Tobi')})     # its players' slots
        job = nethost.HostJob(flow, netplay.parse_request('CONTINUE|0|' + 'f' * 16 + '|'))
        with self.assertRaises(netplay.JobFailed):
            job.prepare_continue()


    def test_the_state_lists_the_saved_games_and_the_name_key_is_the_backends_name(self):
        runs = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__('shutil').rmtree(runs, ignore_errors=True))
        write_save(runs, 'r1', 'player', 'mine-t100', 100, {'1': 'Ana', '2': 'Tobi'},
                   {'id': 'a' * 16, 'name': 'Friday', 'played_ticks': 100, 'tick_hz': 30})

        class Backend(netplay.Backend):
            def saved_games_folder(self):
                return runs

            def chat_name(self):
                return 'Tobi'

        flow = netplay.Flow.__new__(netplay.Flow)
        flow.backend, flow.state, flow.log = Backend(), netplay.State(), lambda *_: None
        flow.show_saved_games()
        rows = flow.state.view()['saved_games'] if isinstance(flow.state.view(), dict) and 'saved_games' in flow.state.view() \
            else flow.state.fields['saved_games']
        self.assertEqual(rows[0]['name'], 'Friday')
        self.assertTrue(rows[0]['note'].startswith('You play player 2 (Tobi)'), rows[0]['note'])
        self.assertEqual(rows[0]['slot'], 2)
        self.assertEqual(flow.name_key(), savedgames.name_key('Tobi'))
        self.assertEqual(flow.saved_game(rows[0]['id'])['players'], 2)


class SaveManagementImprovementsTests(unittest.TestCase):
    """Hosted game name in save XML/description/filenames, playthrough grouping & time-played ordering, and OPENSAVES."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)

    def test_save_description_formats_named_and_desync_saves_cleanly(self):
        self.assertEqual(saves.save_description('Terran Coop', kind='periodic'), 'X4 game - Terran Coop')
        self.assertEqual(saves.save_description('Terran Coop', 'desync', kind='player', save_file='desync'),
                         'X4 game - Terran Coop (desync)')
        self.assertEqual(saves.save_description('Terran Coop', 'Before_gate', kind='player', save_file='save_001'),
                         'X4 game - Terran Coop - Before_gate')
        self.assertEqual(saves.save_description('Terran Coop', 'Chapter 1', kind='milestone'),
                         'X4 game - Terran Coop - Chapter 1')
        # Unnamed or default 'X4 game' does not double-prefix
        self.assertEqual(saves.save_description('', kind='periodic'), 'X4 game')
        self.assertEqual(saves.save_description('X4 game', kind='periodic'), 'X4 game')
        self.assertEqual(saves.save_description('X4 game', 'desync', kind='player', save_file='desync'),
                         'X4 game (desync)')
        self.assertEqual(saves.safe_filename_prefix('Terran Coop!'), 'Terran_Coop')
        self.assertEqual(saves.safe_filename_prefix('X4 game'), '')
        self.assertEqual(saves.safe_filename_prefix('CON'), '')

    def test_collected_saves_write_hosted_game_name_into_xml_header_and_physical_filename(self):
        import gzip
        folder = self.root / 'profile/save'
        (folder / 'mpsave').mkdir(parents=True)
        xml = (b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n'
               b'<save name="MP save 18000" date="1797646829"/>\n</info>\n<universe/>\n</savegame>\n')
        gz_bytes = gzip.compress(xml)
        context = {'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_terran1'},
                   'recipe': {'kind': 'x4ls-play-recipe'}, 'spec': None, 'overlay': 'o'}
        keeper = saves.Collector(self.root / 'runs/r1/saves', keep=3, tick_hz=30, log=lambda *_: None,
                                 context=context, saved_game={'name': 'Terran "A&B" Coop', 'slot': 1})

        # 1) Compressed periodic save
        (folder / 'mpsave/s18000.xml.gz').write_bytes(gz_bytes)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick=18000 file=mpsave/s18000.xml.gz '
                       f'bytes={len(gz_bytes)} sha256={hashlib.sha256(gz_bytes).hexdigest()} ms=100 at=18001', folder)
        # 2) Compressed desync save
        (folder / 'mpsave/s18600.xml.gz').write_bytes(gz_bytes)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=desync-t18600 tick=18600 file=mpsave/s18600.xml.gz '
                       f'bytes={len(gz_bytes)} sha256={hashlib.sha256(gz_bytes).hexdigest()} ms=100 slot=1 save=desync at=18602', folder)
        # 3) Raw .xml periodic save (patched on the fly in Gzipper)
        (folder / 'mpsave/s19200.xml').write_bytes(xml)
        keeper.line(1, f'[X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick=19200 file=mpsave/s19200.xml '
                       f'bytes={len(xml)} sha256={hashlib.sha256(xml).hexdigest()} ms=50 at=19201', folder)
        keeper.poll()
        keeper.finish(30)

        periodic_gz = self.root / 'runs/r1/saves/Terran_A_B_Coop-c1-t18000.xml.gz'
        raw_gz = self.root / 'runs/r1/saves/Terran_A_B_Coop-c1-t19200.xml.gz'
        desync_gz = self.root / 'runs/r1/saves/player/Terran_A_B_Coop-desync-t18600.xml.gz'
        self.assertTrue(periodic_gz.is_file())
        self.assertTrue(raw_gz.is_file())
        self.assertTrue(desync_gz.is_file())

        # XML <save name="..."/> carries the hosted game name (XML-escaped)
        self.assertIn(b'<save name="X4 game - Terran &quot;A&amp;B&quot; Coop" date="1797646829"/>',
                      gzip.decompress(periodic_gz.read_bytes()))
        self.assertIn(b'<save name="X4 game - Terran &quot;A&amp;B&quot; Coop" date="1797646829"/>',
                      gzip.decompress(raw_gz.read_bytes()))
        self.assertIn(b'<save name="X4 game - Terran &quot;A&amp;B&quot; Coop (desync)" date="1797646829"/>',
                      gzip.decompress(desync_gz.read_bytes()))

        # Sidecars match final file hashes and savedgames/rejoin/inplace all discover them
        rows = savedgames.page_rows(self.root / 'runs')
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]['name'], 'Terran "A&B" Coop')
        desync_row = next(s for s in rows[0]['list'] if s['save'] == 'desync')
        self.assertEqual(desync_row['description'], 'X4 game - Terran "A&B" Coop (desync)')

        from lockstep.launcher import inplace, rejoin
        found_desync = rejoin.desync_save(self.root / 'runs/r1')
        self.assertIsNotNone(found_desync)
        self.assertEqual(found_desync['save'], desync_gz)
        moved = inplace.archive_saves(self.root / 'runs/r1', log=lambda *_: None)
        self.assertIn(periodic_gz, moved)
        self.assertIn(desync_gz, moved)

    def test_playthrough_grouping_and_ordering_by_time_played(self):
        runs = self.root / 'runs'
        # Legacy run without game.id whose save was later continued (game.id = legacy save's id)
        legacy = write_save(runs, 'r0', 'periodic', 'c1-t18000', 18000, {'1': 'Ana', '2': 'Tobi'},
                            game=None, collected='2026-12-01 10:00:00')
        legacy_id = hashlib.sha256(legacy.read_bytes()).hexdigest()[:16]
        game = {'id': legacy_id, 'name': 'Terran Coop', 'tick_hz': 30}
        # Longer playtime save collected EARLIER than a shorter playtime save (e.g. player briefly reloaded an older save)
        write_save(runs, 'r1', 'periodic', 'Terran_Coop-c1-t72000', 72000, {'1': 'Ana', '2': 'Tobi'},
                   dict(game, played_ticks=216000), collected='2026-12-02 20:00:00')    # 2:00 played
        write_save(runs, 'r2', 'player', 'Earlier_branch-t9000', 9000, {'1': 'Ana', '2': 'Tobi'},
                   dict(game, played_ticks=54000), collected='2026-12-03 09:00:00')     # 0:30 played (newer mtime!)
        write_save(runs, 'r3', 'player', 'desync-t108000', 108000, {'1': 'Ana', '2': 'Tobi'},
                   dict(game, played_ticks=324000), collected='2026-12-02 22:00:00')    # 3:00 played

        grouped = savedgames.games(runs)
        self.assertEqual(len(grouped), 1)   # legacy run merged into the continued playthrough
        self.assertEqual(grouped[0]['name'], 'Terran Coop')
        # Ordered strictly by time played descending (3:00 -> 2:00 -> 0:30 -> 0:10)
        self.assertEqual([s['played_s'] for s in grouped[0]['saves']], [10800, 7200, 1800, 600])
        self.assertEqual(grouped[0]['newest']['label'], 'desync')
        self.assertEqual(grouped[0]['newest']['description'], 'X4 game - Terran Coop (desync)')

    def test_open_saves_request_parsing_and_path_validation(self):
        self.assertEqual(netplay.parse_request('OPENSAVES'), netplay.Request('OPENSAVES'))
        self.assertEqual(netplay.parse_request('OPENSAVES|' + 'a' * 16), netplay.Request('OPENSAVES', save='a' * 16))
        for bad in ('OPENSAVES|../../Windows', 'OPENSAVES|C:\\Windows', 'OPENSAVES|not_hex'):
            self.assertIsNone(netplay.parse_request(bad), bad)

        runs = self.root / 'runs'
        saved_file = write_save(runs, 'r1', 'player', 'Terran_Coop-desync-t900', 900, {'1': 'Ana'},
                                {'id': 'a' * 16, 'name': 'Terran Coop', 'played_ticks': 900, 'tick_hz': 30})
        save_id = hashlib.sha256(saved_file.read_bytes()).hexdigest()[:16]
        opened = []

        class Backend(netplay.Backend):
            def saved_games_folder(self):
                return runs

            def open_saves(self, path):
                opened.append(Path(path))

        flow = netplay.Flow.__new__(netplay.Flow)
        flow.backend, flow.state, flow.log = Backend(), netplay.State(), lambda *_: None
        flow.lock = threading.RLock()
        flow.job = None
        flow.request('OPENSAVES')
        flow.request(f'OPENSAVES|{save_id}')
        self.assertEqual(opened, [runs, saved_file])


if __name__ == '__main__':
    unittest.main()
