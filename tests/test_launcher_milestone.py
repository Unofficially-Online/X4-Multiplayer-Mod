"""Milestone saves in x4ls play and x4ls continue (src/lockstep/launcher/saves.py, milestone.py, netkit.py's host form).
Synthetic: log rows, saves in X4's line shape and sidecars written here; the overlay builder is a stand-in. No X4."""
import contextlib
import gzip
import hashlib
import io
import itertools
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import unittest
import xml.etree.ElementTree as ET
import zlib
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import milestone, netkit, saves  # noqa: E402

NAME = 'terran_cadet-M1-slot2'


def saved_row(client, tick, body):
    return (f'[=ERROR=] 99.1 [X4LAN] NATIVE_GATE MILESTONE_SAVE saved name={NAME} tick={tick} file=mpsave/s{tick}.xml.gz '
            f'bytes={len(body)} sha256={hashlib.sha256(body).hexdigest()} ms=2600 at={tick + 1}')


def slot_row(tick, slot, player, ship, inventory='-', walking=0, active=None, post=None):
    return (f'[X4LAN] NATIVE_GATE SAVE_SLOT name={NAME} tick={tick} slot={slot} player={player} ship={ship} walking={walking} '
            f'inventory={inventory} research=-' + (f' active={active}' if active else '') +
            (f' chat=- post={post}' if post else '') + f' at={tick - 25}')


class CollectorTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        root = Path(self.dir.name)
        self.profiles = {k: root / f'profile{k}/save' for k in (1, 2)}
        for folder in self.profiles.values():
            (folder / 'mpsave').mkdir(parents=True)
        self.log = []
        self.context = {'session': {'players': 2, 'mode': 'coop'}, 'recipe': {'kind': 'x4ls-play-recipe'}, 'spec': None, 'overlay': 'o'}
        self.keeper = saves.Collector(root / 'run/saves', keep=2, tick_hz=30, log=self.log.append, context=self.context)

    def test_the_blueprint_rows_make_one_list_once_all_parts_are_there(self):
        self.keeper.line(1, slot_row(541, 2, 502, 1002), self.profiles[1])
        row = self.keeper.slot_rows[(1, NAME, 541)][2]
        part = lambda i, wares, slot=2, of=3: self.assertTrue(self.keeper.line(
            1, f'[X4LAN] NATIVE_GATE SAVE_SLOT_BLUEPRINTS name={NAME} tick=541 slot={slot} part={i}/2 of={of} wares={wares} at=516', self.profiles[1]))
        part(2, 'mod_engine_AI')
        part(1, 'error')
        self.assertNotIn('blueprints', row)          # not all of them: none, the launcher then takes what the session was given
        part(1, 'bp_b,bp_a')
        self.assertEqual(row['blueprints'], ['bp_a', 'bp_b', 'mod_engine_AI'])
        part(1, 'bp_a', slot=3)                      # a slot without a row of its own: heard, not kept
        self.assertEqual(sorted(self.keeper.slot_rows[(1, NAME, 541)]), [2])

    def test_the_remembered_stations_make_one_list_once_all_parts_are_there(self):
        self.keeper.line(1, slot_row(541, 2, 502, 1002), self.profiles[1])
        row = self.keeper.slot_rows[(1, NAME, 541)][2]
        part = lambda i, prices, of=3, parts=2, slot=2: self.assertTrue(self.keeper.line(
            1, f'[X4LAN] NATIVE_GATE SAVE_SLOT_PRICES name={NAME} tick=541 slot={slot} part={i}/{parts} of={of} prices={prices} at=516', self.profiles[1]))
        one, two, three = (f'{station:x}:40e8fac78f4aef16' for station in (0xd6024, 0xb3825, 7))
        part(2, three)
        self.assertNotIn('prices', row)
        part(1, f'{one},{two}')
        self.assertEqual(row['prices'], [f'{one} {two}', three])
        part(1, 'none', of=0, parts=1)               # it remembers none: known, and not the same as a save without the row
        self.assertEqual(row['prices'], [])

    def test_a_persons_save_is_collected_with_who_asked(self):
        body = b'world after player 2 pressed quick save'
        (self.profiles[1] / 'mpsave/s361.xml.gz').write_bytes(body)
        self.keeper.line(1, slot_row(361, 2, 502, 1002, 'weapon_x:3').replace(NAME, 'quicksave-t361'), self.profiles[1])
        self.assertTrue(self.keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=quicksave-t361 tick=361 file=mpsave/s361.xml.gz '
                                            f'bytes={len(body)} sha256={hashlib.sha256(body).hexdigest()} ms=2500 slot=2 save=quicksave at=362',
                                         self.profiles[1]))
        self.keeper.poll()
        folder = Path(self.dir.name) / 'run/saves/player'
        self.assertEqual(sorted(p.name for p in folder.iterdir()), ['quicksave-t361.json', 'quicksave-t361.xml.gz'])
        data = json.loads((folder / 'quicksave-t361.json').read_text())
        self.assertEqual((data['kind'], data['asked_by'], data['save_name'], data['save_file'], data['tick']), ('player', 2, 'quicksave', 'quicksave', 361))
        self.assertEqual(data['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 3}])
        self.assertEqual(self.keeper.summary()['player_saves'], ['quicksave-t361'])

    def test_an_inventory_the_probe_could_not_read_is_unknown_not_empty(self):
        # an outside reading, 16 Dec: 'inventory=error' was kept as [] and Continue gave the slot an empty inventory back
        body = b'world after player 2 pressed quick save'
        (self.profiles[1] / 'mpsave/s361.xml.gz').write_bytes(body)
        self.keeper.line(1, slot_row(361, 2, 502, 1002, 'error').replace(NAME, 'quicksave-t361'), self.profiles[1])
        self.keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=quicksave-t361 tick=361 file=mpsave/s361.xml.gz '
                            f'bytes={len(body)} sha256={hashlib.sha256(body).hexdigest()} ms=2500 slot=2 save=quicksave at=362', self.profiles[1])
        self.keeper.poll()
        data = json.loads((Path(self.dir.name) / 'run/saves/player/quicksave-t361.json').read_text())
        self.assertIsNone(data['slots']['2']['inventory'])
        self.assertTrue(data['slots']['2']['inventory_failed'])

    def test_the_inventory_read_right_after_the_save_wins_over_the_earlier_row(self):
        # an outside reading, 16 Dec: the row is read 25 steps before the save; a ware spent in between came back at Continue
        body = b'world after player 2 pressed quick save'
        (self.profiles[1] / 'mpsave/s361.xml.gz').write_bytes(body)
        self.keeper.line(1, slot_row(361, 2, 502, 1002, 'weapon_x:3').replace(NAME, 'quicksave-t361'), self.profiles[1])
        self.keeper.line(1, '[X4LAN] NATIVE_GATE SAVE_SLOT_AFTER name=quicksave-t361 tick=361 slot=2 inventory=weapon_x:1 at=362', self.profiles[1])
        self.keeper.line(1, f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=quicksave-t361 tick=361 file=mpsave/s361.xml.gz '
                            f'bytes={len(body)} sha256={hashlib.sha256(body).hexdigest()} ms=2500 slot=2 save=quicksave at=362', self.profiles[1])
        self.keeper.poll()
        data = json.loads((Path(self.dir.name) / 'run/saves/player/quicksave-t361.json').read_text())
        self.assertEqual(data['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 1}])
        self.assertEqual(data['slots']['2']['inventory_at'], 362)
        self.assertNotIn('throttle', data['slots']['2'])   # an older row

    def test_how_far_a_slots_throttle_was_open_comes_with_the_later_row(self):
        for text, kept in (('0.300000012', 0.300000012), ('-0.25', -0.25), ('1e-05', 1e-05), ('1.2', 1.0), ('-', None), ('1.2.3', None)):
            row = f'[X4LAN] NATIVE_GATE SAVE_SLOT_AFTER name={NAME} tick=541 slot=2 inventory=- throttle={text} at=542'
            self.keeper.slot_rows.clear()
            self.keeper.line(1, slot_row(541, 2, 502, 1002), self.profiles[1])
            self.assertTrue(self.keeper.line(1, row, self.profiles[1]))
            self.assertEqual(self.keeper.slot_rows[(1, NAME, 541)][2].get('throttle'), kept)

    def test_the_ship_a_player_in_the_spacesuit_left_comes_with_its_row(self):
        row = (f'[X4LAN] NATIVE_GATE SAVE_SLOT name={NAME} tick=541 slot=2 player=502 ship=1002 walking=0 inventory=- research=- '
               'active=- chat=- post=- aboard=- left=249361 at=516')
        for text, kept in ((row, '000000000003ce11'), (row.replace(' left=249361', ''), None), (row.replace('249361', '0'), None)):
            self.keeper.slot_rows.clear()
            self.assertTrue(self.keeper.line(1, text, self.profiles[1]))
            self.assertEqual(self.keeper.slot_rows[(1, NAME, 541)][2].get('left'), kept, text)

    def test_where_a_slot_stood_on_foot_comes_with_the_later_row(self):
        for text, kept in (('256679:1.25,-0.5,3e-05,0.6,-1.0000001', {'room': '000000000003eaa7', 'x': 1.25, 'y': -0.5, 'z': 3e-05, 'fx': 0.6, 'fz': -1.0}),
                           ('-', None), ('none', None), ('0:1,2,3,0,1', None), ('256679:1,2,3,0', None), ('256679:1,2,nan,0,1', None),
                           ('256679:1,2,1e9,0,1', None)):
            row = f'[X4LAN] NATIVE_GATE SAVE_SLOT_AFTER name={NAME} tick=541 slot=2 inventory=- throttle=- at=542 stands={text}'
            self.keeper.slot_rows.clear()
            self.keeper.line(1, slot_row(541, 2, 502, 1002), self.profiles[1])
            self.assertTrue(self.keeper.line(1, row, self.profiles[1]))
            self.assertEqual(self.keeper.slot_rows[(1, NAME, 541)][2].get('stands'), kept, text)

    def test_a_save_of_its_own_world_after_the_connection_was_lost_is_collected_once_written(self):
        """The relay went silent (the host's PC gone): the probe saved this client's world with X4's own SaveGame after the
        gate stopped (LOCAL_SAVE, no hash in the row). It is collected as a person's save once X4 has finished writing."""
        body = b'world of client 2 when the host was gone'
        path = self.profiles[1] / 'save_010.xml.gz'   # (the keeper's folder of a client is its profile's save folder)
        path.write_bytes(body)
        self.keeper.line(1, slot_row(4000, 2, 502, 1002).replace(NAME, 'connection-lost-t4000'), self.profiles[1])
        self.assertTrue(self.keeper.line(1, '[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t4000 tick=4000 '
                                            'file=save_010.xml.gz slot=2 save=save_010 ok=true at=4000', self.profiles[1]))
        self.assertFalse(self.keeper.line(1, '[X4LAN] NATIVE_GATE LOCAL_SAVE written name=x-t1 tick=1 file=save/a.xml.gz slot=2 '
                                             'save=a ok=false why=not_possible at=1', self.profiles[1]))   # none was written
        folder = Path(self.dir.name) / 'run/saves/player'
        self.keeper.poll()
        self.assertFalse(folder.exists())          # just written: X4 may still be writing it
        old = time.time() - 10
        os.utime(path, (old, old))
        self.keeper.poll()                         # unchanged since the last look and old enough: collected
        self.assertFalse(folder.exists())
        self.keeper.poll()
        self.assertEqual(sorted(p.name for p in folder.iterdir()), ['connection-lost-t4000.json', 'connection-lost-t4000.xml.gz'])
        data = json.loads((folder / 'connection-lost-t4000.json').read_text())
        self.assertEqual((data['kind'], data['asked_by'], data['save_file'], data['tick'], data['sha256']),
                         ('player', 2, 'save_010', 4000, hashlib.sha256(body).hexdigest()))
        self.assertTrue(data['clients']['1']['verified'])
        self.assertIn('2', data['slots'])

    def test_a_local_save_x4_still_writes_is_waited_for_by_the_clock(self):
        """31 Dec 2026, a real game: X4 said 'written', its file had its name only 10 s later. The launcher looked 30 times in
        3 s, gave the save up, and a server went on from the one before."""
        path = self.profiles[1] / 'x4online_lost.xml.gz'
        row = ('[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t{0} tick={0} file=x4online_lost.xml.gz slot=1 '
               'save=x4online_lost ok=true at={0}')
        folder = Path(self.dir.name) / 'run/saves/player'
        began = time.monotonic()
        with mock.patch.object(saves.time, 'monotonic', return_value=began) as clock:
            self.keeper.line(1, row.format(1234), self.profiles[1])
            for i in range(200):                   # ten looks a second, as in a game
                clock.return_value = began + i / 10
                self.keeper.poll()
            self.assertEqual((len(self.keeper.milestone_pending), self.log), (1, []))
            path.write_bytes(b'the world at the stop')
            old = time.time() - 10
            os.utime(path, (old, old))
            self.keeper.poll()
            self.keeper.poll()
            self.assertTrue((folder / 'connection-lost-t1234.xml.gz').is_file())
            self.keeper.line(1, row.format(2000), self.profiles[1])   # one that never comes
            clock.return_value += saves.LOCAL_COMES_S - 1
            self.keeper.poll()
            self.assertEqual(len(self.keeper.milestone_pending), 1)
            clock.return_value += 1
            self.keeper.poll()
            self.assertEqual(self.keeper.milestone_pending, [])
        self.assertIn('connection-lost-t2000 not found', self.log[-1])

    def test_an_earlier_games_file_of_that_name_is_not_this_local_save(self):
        """The row names the file only (no hash): an X4 kept from round to round may still hold an earlier game's
        save_010 that was never collected. That older file is not this step's save (it would be taken as 'verified' and
        Continue would start from the earlier world); the collector waits for X4's own (an outside reading, 16 Dec)."""
        path = self.profiles[1] / 'save_010.xml.gz'
        path.write_bytes(b'world of an earlier game')
        old = time.time() - 600
        os.utime(path, (old, old))
        self.keeper.line(1, '[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t4000 tick=4000 '
                            'file=save_010.xml.gz slot=2 save=save_010 ok=true at=4000', self.profiles[1])
        folder = Path(self.dir.name) / 'run/saves/player'
        for _ in range(3):
            self.keeper.poll()
        self.assertFalse(folder.exists())
        self.assertTrue(path.is_file())
        self.assertEqual(sum('an earlier game' in line for line in self.log), 1)
        body = b'world of client 2 when the host was gone'
        path.write_bytes(body)                     # X4's own save of this step
        recent = time.time() - 10
        os.utime(path, (recent, recent))
        self.keeper.poll()
        self.keeper.poll()
        data = json.loads((folder / 'connection-lost-t4000.json').read_text())
        self.assertEqual(data['sha256'], hashlib.sha256(body).hexdigest())

    def test_the_runs_end_waits_for_a_local_save_just_announced(self):
        """hl10b (7 Dec): the session ended with the connection and the run's result came at once; the save the ended page
        named was announced but not yet settled, so it was never collected. finish() waits for it (at most local_wait)."""
        path = self.profiles[1] / 'save_010.xml.gz'
        path.write_bytes(b'world of client 2 when its host crashed')
        self.keeper.line(1, '[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t3346 tick=3346 '
                            'file=save_010.xml.gz slot=2 save=save_010 ok=true at=3346', self.profiles[1])
        self.keeper.poll()
        folder = Path(self.dir.name) / 'run/saves/player'
        self.assertFalse(folder.exists())
        with mock.patch.object(saves, 'LOCAL_SETTLE_S', 0.2):
            self.keeper.finish(local_wait=10, nap=0.05)
        self.assertEqual(sorted(p.name for p in folder.iterdir()), ['connection-lost-t3346.json', 'connection-lost-t3346.xml.gz'])
        self.assertIn('waiting for 1 save(s) to be written before the run ends', self.log)
        # a host-left (or desync, or a person's) save whose file is not there yet as the run ends (its player closed X4
        # right after the ended page): the same wait
        body = b'world when the host left'
        row = (f'[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=host-left-t2616 tick=2616 file=mpsave/s2616.xml.gz bytes={len(body)} '
               f'sha256={hashlib.sha256(body).hexdigest()} ms=2400 slot=2 save=hostleft at=2618')
        self.assertTrue(self.keeper.line(1, row, self.profiles[1]))
        self.keeper.poll()
        self.assertNotIn('host-left-t2616.xml.gz', [p.name for p in folder.iterdir()])
        import threading
        threading.Timer(0.3, lambda: (self.profiles[1] / 'mpsave/s2616.xml.gz').write_bytes(body)).start()
        self.keeper.finish(local_wait=10, nap=0.05)
        self.assertIn('host-left-t2616.xml.gz', [p.name for p in folder.iterdir()])
        self.assertEqual(self.keeper.summary()['player_saves'], ['connection-lost-t3346', 'host-left-t2616'])
        # a file that never comes: the wait ends (its tries, or local_wait)
        self.keeper.line(1, '[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t5000 tick=5000 '
                            'file=save_011.xml.gz slot=2 save=save_011 ok=true at=5000', self.profiles[1])
        started = time.time()
        self.keeper.finish(local_wait=0.5, nap=0.05)
        self.assertLess(time.time() - started, 5)

    def test_one_file_per_milestone_with_every_clients_hash_and_the_slots(self):
        bodies = {1: b'world as client 1 saved it', 2: b'world as client 2 saved it'}
        for client in (2, 1):   # client 2's row first: client 1's file is kept all the same
            self.assertTrue(self.keeper.line(client, '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot2 age=10 due=481 save=541 at=301',
                                             self.profiles[client]))
            self.assertTrue(self.keeper.line(client, slot_row(541, 1, 501, 1001), self.profiles[client]))
            self.assertTrue(self.keeper.line(client, slot_row(541, 2, 502, 1002, 'software_scannerobjectmk3:1,weapon_x:3', active='3:plot',
                                                              post='gunnercontrol'),
                                             self.profiles[client]))
            (self.profiles[client] / 'mpsave/s541.xml.gz').write_bytes(bodies[client])
            self.assertTrue(self.keeper.line(client, saved_row(client, 541, bodies[client]), self.profiles[client]))
            self.keeper.poll()
        folder = Path(self.dir.name) / 'run/saves/milestones'
        self.assertEqual(sorted(p.name for p in folder.iterdir()), [NAME + '.json', NAME + '.xml.gz'])
        self.assertEqual((folder / f'{NAME}.xml.gz').read_bytes(), bodies[1])
        self.assertEqual(list((self.profiles[2] / 'mpsave').iterdir()), [])   # client 2's file: hashed and gone
        data = json.loads((folder / f'{NAME}.json').read_text())
        self.assertEqual((data['format'], data['story'], data['milestone'], data['slot'], data['tick'], data['client']),
                         ('X4LAN_MILESTONE_SAVE_1', 'terran_cadet', 1, 2, 541, 1))
        self.assertEqual(data['sha256'], hashlib.sha256(bodies[1]).hexdigest())
        self.assertEqual(sorted(data['clients']), ['1', '2'])
        self.assertTrue(all(c['verified'] for c in data['clients'].values()))
        self.assertEqual(data['slots']['2'], {'player': f'{502:016x}', 'ship': f'{1002:016x}', 'walking': False, 'research': [],
                                              'inventory': [{'ware': 'software_scannerobjectmk3', 'amount': 1}, {'ware': 'weapon_x', 'amount': 3}],
                                              'active': [3, 'plot'], 'chat': None,   # its active mission: the 3rd of the list, a plot
                                              'post': 'gunnercontrol'})               # saved at the gunner post
        self.assertIsNone(data['slots']['1']['post'])
        self.assertIsNone(data['slots']['1']['inventory'])   # slot 1: X4's own player, kept in the save itself
        self.assertIsNone(data['slots']['1']['active'])      # ...and its active mission (the manager's own)
        self.assertEqual(data['session'], self.context['session'])
        self.assertEqual(data['reached']['due'], 481)
        self.assertIn('cadet part 1', data['title'])
        self.assertEqual(self.keeper.summary()['milestones'], [NAME])
        self.assertEqual(self.keeper.summary()['ticks'], [])   # never among the periodic saves (never pruned)

    def test_a_raw_milestone_save_is_gzipped_and_continues_from_the_gz(self):
        # native_gate_save_raw: s<T>.xml and the XML's hash; the kept file is gzipped, its sidecar names the .gz with the .gz's
        # hash (what x4ls continue checks) and keeps every client's XML hash.
        body = b'<savegame>world at the milestone</savegame>'
        for client in (1, 2):
            (self.profiles[client] / 'mpsave/s541.xml').write_bytes(body)
            row = saved_row(client, 541, body).replace('file=mpsave/s541.xml.gz', 'file=mpsave/s541.xml')
            self.assertTrue(self.keeper.line(client, row, self.profiles[client]))
        self.keeper.poll()
        self.keeper.finish(30)
        folder = Path(self.dir.name) / 'run/saves/milestones'
        self.assertEqual(sorted(p.name for p in folder.iterdir()), [NAME + '.json', NAME + '.xml.gz'])
        gz = folder / f'{NAME}.xml.gz'
        self.assertEqual(gzip.decompress(gz.read_bytes()), body)
        data = json.loads((folder / f'{NAME}.json').read_text())
        self.assertEqual((data['file'], data['sha256'], data['bytes']), (gz.name, hashlib.sha256(gz.read_bytes()).hexdigest(), gz.stat().st_size))
        self.assertEqual(data['xml_sha256'], hashlib.sha256(body).hexdigest())
        self.assertEqual({c['sha256'] for c in data['clients'].values()}, {hashlib.sha256(body).hexdigest()})
        self.assertEqual(milestone.sha256(gz), data['sha256'])   # x4ls continue's check of the file against its sidecar

    def test_a_file_other_than_the_one_the_gate_hashed_is_not_verified_and_a_verified_copy_wins(self):
        # issue #10 (16 Dec): a raw save whose bytes differ from the gate's hash was gzipped and its sidecar named the gz's
        # hash, so x4ls continue's own check of the file passed; 'verified' false says it (milestone.prepare refuses it)
        body = b'<savegame>world at the milestone</savegame>'
        (self.profiles[1] / 'mpsave/s541.xml').write_bytes(body.replace(b'world', b'w0rld'))
        self.keeper.line(1, saved_row(1, 541, body).replace('file=mpsave/s541.xml.gz', 'file=mpsave/s541.xml'), self.profiles[1])
        self.keeper.poll()
        self.keeper.finish(30)
        folder = Path(self.dir.name) / 'run/saves/milestones'
        data = json.loads((folder / f'{NAME}.json').read_text())
        self.assertEqual((data['verified'], data['sha256']), (False, milestone.sha256(folder / f'{NAME}.xml.gz')))
        # client 2's file, the one its gate hashed: it takes the unverified one's place (before: deleted, the lower client's kept)
        (self.profiles[2] / 'mpsave/s541.xml.gz').write_bytes(body)
        self.keeper.line(2, saved_row(2, 541, body), self.profiles[2])
        self.keeper.poll()
        data = json.loads((folder / f'{NAME}.json').read_text())
        self.assertEqual((data['verified'], data['client'], (folder / f'{NAME}.xml.gz').read_bytes()), (True, 2, body))
        self.assertEqual(sorted(p.name for p in folder.iterdir()), [NAME + '.json', NAME + '.xml.gz'])

    def test_a_save_row_whose_length_is_not_the_files_is_not_verified(self):
        body = b'world as client 1 saved it'
        (self.profiles[1] / 'mpsave/s541.xml.gz').write_bytes(body)
        self.keeper.line(1, saved_row(1, 541, body).replace(f'bytes={len(body)}', f'bytes={len(body) + 1}'), self.profiles[1])
        self.keeper.poll()
        data = json.loads((Path(self.dir.name) / f'run/saves/milestones/{NAME}.json').read_text())
        self.assertFalse(data['verified'])

    def test_a_file_the_gate_did_not_announce_is_said(self):
        (self.profiles[1] / 'mpsave/s541.xml.gz').write_bytes(b'other bytes')
        self.keeper.line(1, saved_row(1, 541, b'the bytes the gate hashed'), self.profiles[1])
        self.keeper.poll()
        self.assertTrue(any('SHA-256 DIFFERS' in line for line in self.log))
        data = json.loads((Path(self.dir.name) / f'run/saves/milestones/{NAME}.json').read_text())
        self.assertFalse(data['verified'])

    def test_the_context_of_an_overlay(self):
        root = Path(self.dir.name)
        spec = {'format': 'X4LAN_SESSION_START_SPEC_1', 'players': 2}
        (root / 'sess').mkdir()
        (root / 'sess/spec.json').write_text(json.dumps(spec))
        session = {'players': 2, 'snapshot': {'path': str(root / 'sess/session-save.xml.gz')},
                   'spec_sha256': hashlib.sha256(json.dumps(spec, sort_keys=True).encode()).hexdigest()}
        (root / 'overlay').mkdir()
        (root / 'overlay/play-recipe.json').write_text(json.dumps({'kind': 'x4ls-play-recipe', 'session': session}))
        context = saves.overlay_context(root / 'overlay')
        self.assertEqual((context['session'], context['spec']), (session, spec))
        self.assertEqual(saves.overlay_context(root / 'missing'), {})


def save_text(players, p1_in_ship=True, slot2_owner='player', flying=False, slot2_suit=False, left='[0x3ce11]', p1_last=None,
              p1_place=None):
    """A session save in X4's line shape: slot 1's scout with X4's player (named), slot 2's fighter with its player. flying:
    slot 1's ship on the ship computer's autopilot at speed, slot 2's in travel mode with boost (as rk8's c3-t18000 had it).
    slot2_suit: slot 2's player out in its spacesuit [0x1968fd] beside its fighter, which drifts empty (as the cadet
    milestone of 3 Dec 2026 had players 2 and 3 at the satellites); left: the player object's lastcontrolled (None: none).
    p1_last: with p1_in_ship False, X4's player walks in a room of a station (the owner's desync save of 9 Dec) and
    last controlled this ship. p1_place: (class, macro) of where it walks instead of the corridor (with or without p1_last;
    the owner's save of 10 Dec after a view bug: on a station's dock pad, 'dockingbay')"""
    p1 = ('<component class="player" macro="character_player_discover_macro" connection="room" name="{1021,402}" owner="player" '
          + (f'lastcontrolled="{p1_last}" ' if p1_last else '') + 'id="[0x69539]">\n<inventory>\n<ware ware="weapon_gen_spacesuit_repairlaser_01_mk1"/>\n</inventory>\n'
          + ('<autopilot nextchecktime="66.47" target="[0x5]"/>\n' if flying else '') + '</component>\n')
    flight1 = ['<velocity>', '<linear x="-226.2" z="-2190.2"/>', '<angular rz="0.57"/>', '</velocity>', '<acceleration>', '<linear z="5"/>',
               '</acceleration>', '<position>', '<read space="[0x4]">', '<offset>', '</offset>', '<velocity>', '<linear z="-2190.2"/>',
               '</velocity>', '<acceleration/>', '</read>', '</position>', '<targetpoints>',
               '<targetpoint refobject="[0x5]" behavior="playerautopilot2" travel="1">', '<offset>', '</offset>', '</targetpoint>',
               '</targetpoints>', '<transition/>'] if flying else []
    flight2 = ['<boost start="290.265"/>', '<sound travel="1"/>'] if flying else []
    engine2 = ['<connection connection="con_engine_01">', '<component class="engine" macro="engine_ter_s_allround_01_mk1_macro" id="[0x3ce20]">',
               '<offset>', '</offset>', '<travel active="1" factor="14"/>', '<connections>', '<connection connection="connectionre">',
               '<component class="effectobject" macro="effect_gen_s_traveldriveexhaust_01_macro" id="[0x3ce21]">',
               '<effect effect="gen_traveldrive_fx_s" duration="-1"/>', '</component>', '</connection>', '</connections>', '</component>',
               '</connection>', '<connection connection="connectionre">',
               '<component class="effectobject" macro="effect_gen_s_travelbubble_01_exterior_macro" id="[0x3ce22]">',
               '<movement class="scale">', '<scale>', '<value x="34.4"/>', '</scale>', '</movement>', '</component>', '</connection>',
               '<connection connection="connectionre">', '<component class="effectobject" macro="dummyemitter_macro" id="[0x3ce23]">',
               '</component>', '</connection>'] if flying else []
    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<info>',
             '<game start="x4ep1_gamestart_discover" seed="276944566" build="611726"/>', '</info>', '<universe>',
             '<component class="galaxy" macro="xu_ep2_universe_macro" id="[0x1]">', '<connections>', '<connection connection="clusters">',
             '<component class="cluster" macro="cluster_23_macro" id="[0x2]">', '<connections>', '<connection connection="sectors">',
             '<component class="sector" macro="cluster_23_sector001_macro" id="[0x3]">', '<connections>', '<connection connection="zones">',
             '<component class="zone" macro="zone001_cluster_23_sector001_macro" id="[0x4]">', '<connections>',
             '<connection connection="ships">',
             '<component class="ship_s" macro="ship_arg_s_scout_01_a_macro" owner="player" id="[0x69534]">',
             '<movement forceposition="0" player="1" class="player">', '<offset>', '</offset>'] + flight1 + ['</movement>', '<connections>',
             '<connection connection="con_cockpit">', '<component class="cockpit" macro="cockpit_gen_virtual_01_macro" id="[0x69538]">',
             '<connections>', '<connection connection="player">']
    if p1_in_ship:
        lines += p1.splitlines()
    lines += ['</connection>', '</connections>', '</component>', '</connection>', '</connections>', '</component>',
              f'<component class="ship_s" macro="ship_ter_s_fighter_01_a_macro" owner="{slot2_owner}" id="[0x3ce11]">',
              *(['<movement forceposition="0" class="navigation">', '<velocity>', '<linear z="-41.5"/>', '</velocity>', '</movement>']
                if slot2_suit else
                ['<movement forceposition="0" player="1" class="player">', '<targetpoints>',
                 '<targetpoint refobject="[0x3db66]" behavior="playerautopilot2">', '<offset>', '</offset>', '</targetpoint>',
                 '</targetpoints>', '<flightcontrolmodel type="spline"/>', '</movement>']),
              '<offset>', '<position x="1" z="2"/>', '</offset>'] + flight2 + ['<connections>'] + engine2 + [
              '<connection connection="con_cockpit">', '<component class="cockpit" macro="cockpit_gen_virtual_01_macro" id="[0x3ce18]">',
              '<connections>', '<connection connection="player">']
    last = f' lastcontrolled="{left}"' if slot2_suit and left else ''
    p2 = [f'<component class="player" macro="character_player_discover_macro" connection="room" code="JOR-849" owner="player"{last} id="[0x160455]">',
          '<inventory>', '<ware ware="software_scannerobjectmk3"/>', '<ware ware="weapon_x" amount="3"/>', '</inventory>',
          '<blueprints>', '<blueprint ware="module_ter_pier_01"/>', '</blueprints>', '<research>',
          '<research ware="research_radioreceiver" method="research"/>', '</research>',
          '<connections>', '<connection connection="computer">', '<component class="computer" macro="computer" id="[0x160456]">',
          '<inventory>', '<ware ware="not_the_players"/>', '</inventory>', '</component>', '</connection>', '</connections>',
          '</component>'] if players >= 2 else []
    if not slot2_suit:
        lines += p2
    lines += ['</connection>', '</connections>', '</component>', '</connection>', '</connections>', '</component>']
    if slot2_suit:
        lines += ['<component class="spacesuit" macro="ship_arg_xs_spacesuit_01_a_macro" connection="space" owner="player" '
                  'oxygenstarttime="315.867" id="[0x1968fd]">',
                  '<movement refobject="[0x3ce11]" player="1" class="player">', '<refoffset>', '<position x="301.039" y="7.705"/>',
                  '</refoffset>', '<velocity>', '<linear x="-0.971912" y="-2.1005"/>', '</velocity>', '<targetpoints/>', '</movement>',
                  '<offset>', '<position x="303.732" y="-4.261" z="-7.088"/>', '</offset>', '<connections>',
                  '<connection connection="con_cockpit" macro="con_cockpit">',
                  '<component class="cockpit" macro="cockpit_gen_xs_spacesuit_macro" connection="ship" id="[0x1968fe]">',
                  '<connections>', '<connection connection="player">'] + p2 + [
                  '</connection>', '</connections>', '</component>', '</connection>', '<connection connection="con_engine_01">',
                  '<component class="engine" macro="engine_gen_spacesuit_01_mk1_macro" connection="spacesuit" id="[0x1968ff]">',
                  '</component>', '</connection>', '</connections>', '</component>']
    if not p1_in_ship:
        walks = bool(p1_last or p1_place)
        place, place_macro = p1_place or ('room', 'room_ter_corridor_01_macro')
        room = (['<connections>', '<connection connection="space">',
                 f'<component class="{place}" macro="{place_macro}" connection="space" id="[0x78]">', '<connections>',
                 '<connection connection="room">'] if walks else [])
        lines += (['<component class="station" macro="station_macro" owner="argon" id="[0x77]">'] + room + p1.splitlines()
                  + (['</connection>', '</connections>', '</component>', '</connection>', '</connections>'] if walks else []) + ['</component>'])
    lines += ['</connection>', '</connections>', '</component>'] * 4 + ['</universe>', '<md>',
              '<script id="312" name="X4LAN_PlayerIdentity">', '<cue id="7" name="State" state="complete">', '<vars>',
              '<value name="$ordinal" type="largefloat" value="38"/>', '</vars>', '</cue>', '</script>',
              '<script id="313" name="X4LAN_UiReplay">', '</script>',
              '<script id="373" name="X4LAN_LateHulls">', '<cue id="690281" name="Create" state="complete" time="12.1887">',
              '<vars>', '<value name="$ship" type="component" value="[0x1cecf5]"/>', '</vars>', '</cue>', '</script>',
              '<value name="$x" type="component" value="[0x160455]"/>', '</md>', '</savegame>']
    return '\n'.join(lines) + '\n'


FIRST = {'format': 'X4LAN_SESSION_1', 'base_start': 'x4ep1_gamestart_discover', 'base_class': 'c', 'mode': 'coop', 'players': 2,
         'snapshot': {'path': 'C:/first/session-save.xml.gz', 'sha256': 'a' * 64, 'bytes': 1}, 'seed': '276944566', 'build': '611726',
         'player_ship': '00000000000ae828', 'player_macro': 'ship_arg_s_scout_01_a_macro', 'player_sector': 'cluster_23_sector001_macro',
         'fixture': [], 'fixture_form': 'none', 'hulls': {'2': '000000000016fbe1'}, 'first_plots': [], 'spec_sha256': 'b' * 64,
         'slots': {'2': {'gamestart': 'x4ep1_gamestart_terran1', 'class': 'b', 'sector': 'cluster_101_sector001_macro',
                         'ship': 'ship_ter_s_fighter_01_a_macro', 'world_omitted': [], 'story': None,
                         'plots': [{'id': 'story', 'script': 'GS_Terran1', 'copy': 'GS_Terran1_P2', 'cue': 'Start', 'slot': 2}],
                         'kit': {'slot': 2, 'gamestart': 'x4ep1_gamestart_terran1', 'money': 15000, 'omitted': []}}}}
# Own text in the shape of the Terran cadet start script (not the game's file): one step that waits in md.LIB_Generic's
# approach library on the player's object (its default player.entity).
CADET_STEPS = '''<?xml version="1.0" encoding="utf-8"?>
<mdscript name="GS_Terran1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
 <cues>
  <cue name="Start" namespace="this" module="x4ep1_gamestart_terran1">
   <conditions><event_cue_completed cue="md.Setup_Gamestarts.X4ep1_Gamestart_Terran_Shared"/></conditions>
   <cues>
    <cue name="Leave"><conditions><event_object_changed_sector object="player.entity"/></conditions></cue>
    <cue name="Ch2_2_Approach_TraderWreck_Ref" ref="md.LIB_Generic.ApproachObject_Handler">
     <param name="ApproachTarget" value="$TraderWreck"/>
    </cue>
   </cues>
  </cue>
 </cues>
</mdscript>
'''
CADET = {'extension': 'ego_dlc_terran', 'file': 'gs_terran1.xml', 'script': 'GS_Terran1', 'cue': 'Start'}
RECIPE = {'kind': 'x4ls-play-recipe', 'version': 1, 'role': 'session', 'players': 2, 'mode': 'coop', 'minutes': 40.0, 'set': [],
          'open': [], 'join_mode': 'report', 'lua_block': 'Pause,Unpause,SaveGame', 'full_logs': False, 'gate_dll_sha': 'c' * 64,
          'save_every': 10.0}


class ContinueTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)
        (self.root / 'milestones').mkdir()

    def milestone(self, text=None, slots=None, **change):
        path = self.root / f'milestones/{NAME}.xml.gz'
        with gzip.open(path, 'wb') as f:
            f.write((text or save_text(2)).encode())
        data = {'format': 'X4LAN_MILESTONE_SAVE_1', 'name': NAME, 'story': 'terran_cadet', 'milestone': 1, 'slot': 2, 'title': 'cadet part 1',
                'tick': 541, 'file': path.name, 'client': 1, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                'slots': slots if slots is not None else
                {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                 '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False,
                       'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'research': [], 'active': [2, 'plot']}},
                'session': json.loads(json.dumps(FIRST)), 'recipe': dict(RECIPE)}
        data.update(change)
        (self.root / f'milestones/{NAME}.json').write_text(json.dumps(data))
        return path

    def prepare(self, path, log=None, **options):
        calls = []

        def run(cmd, **_):
            calls.append(cmd)
            return mock.Mock(returncode=0, stdout='', stderr='')
        with mock.patch.object(milestone.subprocess, 'run', run):
            result = milestone.prepare(milestone.ContinueOptions(milestone=path, gate_dll=self.root / 'gate.dll', out=self.root / 'new',
                                                                 **options), log=log or (lambda *_: None))
        return result, calls

    def test_every_player_continues_as_saved(self):
        result, calls = self.prepare(self.milestone())
        self.assertEqual(result['outcome'], 'ready')
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            text = f.read()
        self.assertEqual(text.count('<component class="player"'), 1)  # X4 loads one player object
        self.assertIn('id="[0x69539]"', text)                         # X4's own, as saved
        self.assertNotIn('0x160456', text)                            # slot 2's, with what it held
        self.assertIn('value="[0x160455]"', text)                     # scripts' references stay (X4 drops them at the load)
        self.assertNotIn('X4LAN_PlayerIdentity', text)                # its setup runs again (its step counter was the last session's)
        self.assertNotIn('X4LAN_LateHulls', text)                     # it makes the next new players' ships, too
        self.assertIn('X4LAN_UiReplay', text)
        self.assertEqual(text.count('<movement forceposition="0" player="1" class="player">'), 1)   # X4's own player's ship keeps it
        self.assertNotIn('playerautopilot2', text)                    # slot 2's ship: no PlayerController for the gate to refuse
        self.assertIn('<position x="1" z="2"/>', text)                # ...its place kept
        self.assertIn('name="X4LAN_UiReplay"', text)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((session['player_ship'], session['hulls'], session['fixture'], session['fixture_form']),
                         ('0000000000069534', {'2': '000000000003ce11'}, [], 'none'))
        self.assertIsNone(session['slots']['2']['kit'])
        # the story copies stay the slot's; on a PC with the game a headquarters of its own comes to them (milestone.shared_plots)
        self.assertEqual([e for e in session['slots']['2']['plots'] if e['id'] != 'hq'], FIRST['slots']['2']['plots'])
        block = session['continue']
        self.assertEqual((block['format'], block['name'], block['tick']), ('X4LAN_CONTINUE_1', NAME, 541))
        self.assertEqual(block['slots'], {'2': {'inventory': [{'ware': 'weapon_x', 'amount': 4}],   # the probe's row wins
                                                'active': [2, 'plot']}})                           # its active mission again
        self.assertNotIn('refs', block)                               # no script held a player in a cue: nothing to repoint
        self.assertNotIn('post', block['slots']['2'])                 # not at a post: nothing to seat there
        self.assertEqual(session['snapshot']['sha256'], hashlib.sha256((self.root / 'new/session-save.xml.gz').read_bytes()).hexdigest())
        cmd = calls[0]
        self.assertEqual(cmd[cmd.index('--session') + 1], str(self.root / 'new/session.json'))
        self.assertEqual(cmd[cmd.index('--snapshot') + 1], str(self.root / 'new/session-save.xml.gz'))
        state = json.loads((self.root / 'new/continued-from.json').read_text())
        self.assertEqual((state['kept_player'], state['removed_players']), ('0000000000069539', ['0000000000160455']))

    def test_what_scripts_keep_on_a_player_goes_on_with_them(self):
        """27 Dec, md-0296m5-coverb-back: player 1 kept X4's cover ability behind a Resync, player 2 lost it."""
        text = save_text(2).replace(' owner="player" id="[0x160455]">\n', ' owner="player" cover="yaki" id="[0x160455]">\n<blackboard>\n'
                                    '<value name="$x4ep1_player_cover_ability" type="table" value="7"/>\n'
                                    '<value name="$X4LAN_Container" type="component" value="[0x3ce11]"/>\n</blackboard>\n')
        text = text.replace('<md>\n', '<refs type="list">\n</refs>\n<refs type="table">\n<ref id="7"/>\n</refs>\n<md>\n')
        self.assertIn('cover="yaki"', text)
        memory = {'object': '0000000000160455', 'names': ['$x4ep1_player_cover_ability'], 'cover': True}
        value = '<value name="$X4LAN_Kept_0000000000160455_1" type="table" value="7"/>'
        for beside in ('1', '0'):   # the copy beside the scan and the one after it
            for fast in ('1', '0'):
                with self.subTest(beside=beside, fast=fast), mock.patch.dict('os.environ', {'X4MP_COPY_BESIDE_SCAN': beside, 'X4MP_COPY_NATIVE': fast}):
                    logs = []
                    self.prepare(self.milestone(text), log=logs.append)
                    with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
                        copy = f.read()
                    self.assertEqual((copy.count(value), copy.count('$X4LAN_Container')), (1, 0))
                    self.assertGreater(copy.index(value), copy.index('<md>'))
                    session = json.loads((self.root / 'new/session.json').read_text())
                    self.assertEqual(session['continue']['slots']['2']['memory'], memory)
                    milestone.tools()[1].check_continue(session['continue'])
                    self.assertTrue(any('1 value(s) scripts keep on it go to its new one' in line for line in logs), logs)
                    shutil.rmtree(self.root / 'new')
        # a player who did not come back in that session: the values wait in the save, the next session is told of them again
        first = json.loads(json.dumps(FIRST))
        first['continue'] = {'format': 'X4LAN_CONTINUE_1', 'name': NAME, 'slots': {'2': {'inventory': [], 'memory': memory}}}
        gone = {'session': first, 'slots': {'2': {'ship': '000000000003ce11'}}}
        self.assertEqual(milestone.slot_state(2, gone, {}, 'coop', [2])[1]['memory'], memory)

    def test_a_second_resync_at_once_does_not_lose_what_the_first_was_to_give_back(self):
        """share-audit, 27 Dec: saved within three seconds of a load, the new person is there with nothing on it."""
        memory = {'object': '00000000000abcde', 'names': ['$x4ep1_player_cover_ability'], 'cover': True}
        waits = ('<value name="$X4LAN_Kept_00000000000abcde" type="integer" value="1"/>\n'
                 '<value name="$X4LAN_Kept_00000000000abcde_1" type="table" value="7"/>\n')
        for there in (True, False):   # the mark says whether they were given
            text = save_text(2).replace('<md>\n', '<refs type="list">\n</refs>\n<refs type="table">\n<ref id="7"/>\n</refs>\n<md>\n<vars>\n'
                                        + (waits if there else '<value name="$Other" type="integer" value="1"/>\n') + '</vars>\n')
            session = json.loads(json.dumps(FIRST))
            session['continue'] = {'format': 'X4LAN_CONTINUE_1', 'name': NAME, 'slots': {'2': {'inventory': [], 'memory': memory}}}
            logs = []
            self.prepare(self.milestone(text, session=session), log=logs.append)
            block = json.loads((self.root / 'new/session.json').read_text())['continue']
            self.assertEqual(block['slots']['2'].get('memory'), memory if there else None)
            self.assertEqual(any('were still waiting for its new one' in line for line in logs), there, logs)
            milestone.tools()[1].check_continue(block)
            with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
                self.assertEqual(f.read().count('$X4LAN_Kept_00000000000abcde'), 2 if there else 0)
            shutil.rmtree(self.root / 'new')

    def test_an_inventory_not_read_at_the_save_is_the_saved_player_objects_or_said_to_be_lost(self):
        # an outside reading, 16 Dec: a failed read must not become an empty inventory at Continue without a word
        row1 = {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []}
        failed = {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': None,
                  'inventory_failed': True, 'research': []}
        self.prepare(self.milestone(slots={'1': row1, '2': failed}))
        block = json.loads((self.root / 'new/session.json').read_text())['continue']
        self.assertEqual(block['slots']['2']['inventory'], [{'ware': 'software_scannerobjectmk3', 'amount': 1}, {'ware': 'weapon_x', 'amount': 3}])
        shutil.rmtree(self.root / 'new')
        # the row names a player object the save does not hold: nothing true to give back. Refused until 25 Dec (main: only what
        # X4 itself could not load is refused): begun without, and said
        logs = []
        self.prepare(self.milestone(slots={'1': row1, '2': dict(failed, player='00000000000abcde')}), log=logs.append)
        block = json.loads((self.root / 'new/session.json').read_text())['continue']
        self.assertEqual(block['slots']['2']['inventory'], [])
        self.assertTrue(any('slot 2: its inventory could not be read when this game was saved: it begins with none' in line for line in logs), logs)

    def test_a_slots_throttle_goes_to_the_session(self):
        slots = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                 '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': [],
                       'throttle': 0.25}}
        self.prepare(self.milestone(slots=slots))
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['continue']['slots']['2'].get('throttle'), 0.25)
        tool = __import__('native_gate_milestones')
        self.assertIn('throttle=0.25', next(x for x in tool.continue_lines(session) if 'native_gate_continue' in x))
        for wrong in (1.5, 'open', True):
            session['continue']['slots']['2']['throttle'] = wrong
            with self.assertRaisesRegex(tool.MilestoneError, 'slot 2: throttle'):
                tool.continue_lines(session)

    def test_what_a_company_remembers_goes_to_the_session(self):
        """Own companies, row 544: the stations whose prices player 2 knew at the save; [] none, no list: a save from before."""
        session = dict(FIRST, mode='factions')
        session['slots'] = json.loads(json.dumps(FIRST['slots']))
        tool = __import__('native_gate_milestones')
        list1 = 'd6024:40e8fac78f4aef16 b3825:bff0000000000000'
        for prices, want in (([list1, '7:40e8fac78f4aef16'], f"prices={{'{list1}','7:40e8fac78f4aef16'}}"), ([], 'prices={}'), (None, None)):
            with self.subTest(prices):
                shutil.rmtree(self.root / 'new', ignore_errors=True)
                slots = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                         '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': [],
                               **({'prices': prices} if prices is not None else {})}}
                with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
                    self.prepare(self.milestone(slots=slots, session=session, recipe=dict(RECIPE, mode='factions')))
                made = json.loads((self.root / 'new/session.json').read_text())
                self.assertEqual(made['continue']['slots']['2'].get('prices'), prices)
                line = next(x for x in tool.continue_lines(made) if 'native_gate_continue' in x)
                self.assertIn(want, line) if want else self.assertNotIn('prices=', line)
        for wrong in ('d6024:1', ["d6024:40e8fac78f4aef16'"], ['d6024'], [''], [7]):
            made['continue']['slots']['2']['prices'] = wrong
            with self.assertRaisesRegex(tool.MilestoneError, 'slot 2: prices'):
                tool.continue_lines(made)

    def test_a_slot_saved_in_travel_mode_flies_in_it_again(self):
        """X4 writes the mode into every player's own line; player 1's stays there, players 2..N's goes to the session (26 Dec)."""
        tool = __import__('native_gate_milestones')
        text = save_text(2).replace(' id="[0x160455]"', ' activity="travel" id="[0x160455]"')
        self.assertEqual(text.count('activity="travel"'), 1)
        flew = {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': [], 'throttle': 1.0}
        slot1 = {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []}

        def begun(saved, row, **options):
            shutil.rmtree(self.root / 'new', ignore_errors=True)
            self.prepare(self.milestone(saved, slots={'1': slot1, '2': row}), **options)
            session = json.loads((self.root / 'new/session.json').read_text())
            return session, next(x for x in tool.continue_lines(session) if 'native_gate_continue' in x)
        session, line = begun(text, flew)
        self.assertIs(session['continue']['slots']['2'].get('travel'), True)
        self.assertIn('travel=true', line)
        for saved, row, options in ((save_text(2), flew, {}),                            # not in travel mode
                                    (text, dict(flew, throttle=None), {}),               # not at the helm of the ship it flew
                                    (text, dict(flew, post='gunnercontrol'), {}),
                                    (text, flew, {'keep_flight': True})):                # the drive runs on as saved
            with self.subTest(row=row, options=options):
                session2, line = begun(saved, row, **options)
                self.assertNotIn('travel', session2['continue']['slots']['2'])
                self.assertNotIn('travel=', line)
        for wrong in (dict(travel=1), dict(travel=True, throttle=None)):
            slot = dict(session['continue']['slots']['2'], **wrong)
            with self.assertRaisesRegex(tool.MilestoneError, 'slot 2: travel'):
                tool.continue_lines(dict(session, **{'continue': dict(session['continue'], slots=dict(session['continue']['slots'], **{'2': slot}))}))

    def test_who_flew_in_travel_mode_and_lost_the_ship_begins_at_rest_in_the_other_one(self):
        """An outside reading, 26 Dec: the word stayed on a player who gets a new ship, and the check refused the save for everybody."""
        tool = __import__('native_gate_milestones')
        spare = self.owned('0x4bb20', 'x4lan_player2', cockpit=True)
        at = '<connection connection="ships">\n'
        for name, more, ship in (('a new ship', '', milestone.late_hull(2)), ('another of their own', spare, '000000000004bb20')):
            with self.subTest(name):
                self.setUp()
                text = save_text(2, slot2_owner='argon').replace(' id="[0x160455]"', ' activity="travel" id="[0x160455]"')
                self.assertEqual(text.count('activity="travel"'), 1)
                first = {**json.loads(json.dumps(FIRST)), 'mode': 'factions'}
                result, session, _ = self.with_hull(self.milestone(text.replace(at, at + more, 1), session=first, recipe=dict(RECIPE, mode='factions')))
                self.assertEqual((result['outcome'], session['hulls']['2']), ('ready', ship))
                self.assertFalse({'travel', 'throttle'} & set(session['continue']['slots']['2']))
                self.assertNotIn('travel=', next(x for x in tool.continue_lines(session) if 'native_gate_continue' in x))

    def test_a_slot_saved_at_a_post_takes_its_first_seat_there(self):
        slots = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': [],
                       'post': None},
                 '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': [],
                       'post': 'gunnercontrol'}}
        result, _ = self.prepare(self.milestone(slots=slots))
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['continue']['slots']['2'].get('post'), 'gunnercontrol')
        line = next(x for x in __import__('native_gate_milestones').continue_lines(session) if 'native_gate_continue' in x)
        self.assertIn("post='gunnercontrol'", line)

    def test_every_players_ship_starts_at_rest(self):
        # rk9, 24 Nov: player 2's ship was saved in travel mode at full speed and flew on into the void at once
        saved = save_text(2, flying=True)
        result, _ = self.prepare(self.milestone(saved))
        self.assertEqual(result['outcome'], 'ready')
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            text = f.read()
        ET.fromstring(text)                                            # still one document
        self.assertNotIn('<travel ', text)                             # slot 2's travel drive off
        self.assertNotIn('traveldriveexhaust', text)                   # ...and its effects gone, with their connections
        self.assertNotIn('travelbubble', text)
        self.assertIn('dummyemitter_macro', text)                      # another effect object stays
        self.assertNotIn('<connections>\n</connections>', text)       # X4 writes no empty connections
        self.assertIn('<boost/>', text)
        self.assertNotIn('<boost start', text)
        self.assertNotIn('<sound', text)
        self.assertNotIn('2190', text)                                 # player 1's ship: no speed...
        self.assertNotIn('<linear z="5"/>', text)                      # ...no acceleration...
        self.assertIn('<targetpoints/>', text)                         # ...no autopilot path
        self.assertNotIn('playerautopilot2', text)
        self.assertIn('<autopilot nextchecktime="66.47"/>', text)      # X4's player: the ship computer's target gone
        self.assertIn('<transition/>', text)
        state = json.loads((self.root / 'new/continued-from.json').read_text())
        self.assertEqual({k: v for k, v in state['flight'].items() if k != 'ships'},
                         {'form': 'rest', 'still': 4, 'travel': 1, 'effects': 2, 'boost': 1, 'autopilot': 1, 'helms': 0, 'places': 0})
        self.assertEqual(state['flight']['ships'], ['000000000003ce11', '0000000000069534'])
        # the flag keeps the flight as saved (only the second ship's PlayerController goes, as before)
        shutil.rmtree(self.root / 'new')
        self.prepare(self.milestone(saved), keep_flight=True)
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            kept = f.read()
        for part in ('<travel active="1" factor="14"/>', 'traveldriveexhaust', 'travelbubble', '<boost start="290.265"/>', '<sound travel="1"/>',
                     '<linear x="-226.2" z="-2190.2"/>', 'target="[0x5]"'):
            self.assertIn(part, kept)
        self.assertEqual(json.loads((self.root / 'new/continued-from.json').read_text())['flight'], 'kept')

    def test_without_rows_the_saved_player_object_tells_the_ship_and_what_it_held(self):
        session = dict(FIRST, mode='factions')
        session['slots'] = json.loads(json.dumps(FIRST['slots']))
        # no game data of this PC: the libraries are continued as saved (top_up_libraries has its own test)
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            self.prepare(self.milestone(slots={}, session=session, recipe=dict(RECIPE, mode='factions')))
        block = json.loads((self.root / 'new/session.json').read_text())['continue']
        self.assertEqual(block['slots']['2'], {'inventory': [{'ware': 'software_scannerobjectmk3', 'amount': 1}, {'ware': 'weapon_x', 'amount': 3}],
                                               'blueprints': ['module_ter_pier_01'], 'research': ['research_radioreceiver']})
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['hulls'], {'2': '000000000003ce11'})

    def test_a_save_made_while_somebody_walked_keeps_the_blueprints(self):
        """25 Dec, own companies: the gate has the player objects of the slots 2..N off X4's tree while anybody is on foot, so
        such a save has none, and with it none of their blueprints: a Resync gave them back what a new player has."""
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': ['research_x']}}
        text = save_text(2, slot2_owner='x4lan_player2')
        given = {'slots': {'2': {'inventory': [], 'blueprints': ['bp_bought', 'bp_start'], 'research': ['research_x']}}}
        for name, block, kit, saved, want in (
                ('in the save', given, ['bp_start'], text, ['module_ter_pier_01']),
                ('its row has them', given, ['bp_start'], self.off_the_tree(text), ['bp_bought', 'bp_learned', 'bp_start']),
                ('the session was continued itself', given, ['bp_start'], self.off_the_tree(text), ['bp_bought', 'bp_start']),
                ('a first session', None, ['bp_start'], self.off_the_tree(text), ['bp_start'])):
            with self.subTest(name):
                self.setUp()
                rows['2'].pop('blueprints', None)
                if name in ('its row has them', 'in the save'):   # the save's own object first
                    rows['2']['blueprints'] = ['bp_bought', 'bp_learned', 'bp_start']
                session = {**json.loads(json.dumps(FIRST)), 'mode': 'factions'}
                session['slots']['2']['kit'] = {**(session['slots']['2'].get('kit') or {}), 'blueprints': kit}
                if block:
                    session['continue'] = block
                logs = []
                with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
                    self.prepare(self.milestone(saved, slots=rows, session=session, recipe=dict(RECIPE, mode='factions')), log=logs.append)
                got = json.loads((self.root / 'new/session.json').read_text())['continue']['slots']['2']
                self.assertEqual((sorted(got['blueprints']), got['research']), (want, ['research_radioreceiver'] if name == 'in the save' else ['research_x']))
                self.assertNotIn('blueprints_as', got)
                self.assertTrue(any(f'{len(want)} blueprint(s) as ' in line for line in logs), logs)

    def test_a_continued_factions_game_tops_up_each_company_once_with_its_starts_library(self):
        """18 Dec: in own-company games players 2..N held their start's blueprints without X4's defaults for a new game
        (X4 gives them to its own player alone). A continue adds what a new player on that slot's start has and the save
        lacks, never takes anything away, and a game continued again adds nothing more."""
        class Catalog:
            lists = {'alpha_start': {'blueprints': ['bp_a1', 'bp_a2'], 'research': ['rs_a']},
                     'beta_start': {'blueprints': ['bp_b1']}}

            def record(self, sid):
                if sid not in self.lists:
                    raise milestone.tools()[3].gamestarts.CatalogError(sid)
                return {'player': self.lists[sid]}

            def defaults(self, sid):
                return {'blueprints': ['bp_v1'], 'research': ['rs_v']} if sid != 'beta_start' else {'blueprints': [], 'research': []}

        session = {'mode': 'factions', 'base_start': 'alpha_start',
                   'slots': {'2': {'gamestart': 'alpha_start'}, '3': {'gamestart': 'beta_start'}, '4': {}},
                   'continue': {'slots': {'2': {'blueprints': ['bp_a1', 'bp_bought'], 'research': []},
                                          '3': {'blueprints': ['bp_b1'], 'research': ['rs_b']},
                                          '4': {'inventory': []}}}}
        said = []
        added = milestone.top_up_libraries(session, Catalog(), said.append)
        self.assertEqual(added, {2: {'blueprints': ['bp_a2', 'bp_v1'], 'research': ['rs_a', 'rs_v']},
                                 4: {'blueprints': ['bp_a1', 'bp_a2', 'bp_v1'], 'research': ['rs_a', 'rs_v']}})   # 4: the base start's
        slots = session['continue']['slots']
        self.assertEqual(slots['2']['blueprints'], ['bp_a1', 'bp_a2', 'bp_bought', 'bp_v1'])   # the bought one kept
        self.assertEqual(slots['3'], {'blueprints': ['bp_b1'], 'research': ['rs_b']})          # had all of its start's
        self.assertTrue(any(line.startswith("slot 2: its company's library gets") and 'bp_v1' in line for line in said), said)
        milestones = milestone.tools()[1]
        milestones.check_continue(dict(session['continue'], format=milestones.CONTINUE_FORMAT, name='desync-t100'))
        # continued again (the next save holds them): nothing added, nothing taken away
        before = json.loads(json.dumps(session))
        self.assertEqual(milestone.top_up_libraries(session, Catalog(), said.append), {})
        self.assertEqual(session, before)
        # coop: one shared library, X4's player's, as saved
        coop = dict(json.loads(json.dumps(before)), mode='coop')
        self.assertEqual(milestone.top_up_libraries(coop, Catalog(), said.append), {})

    def test_the_references_to_the_players_are_repointed(self):
        # User request 4 Dec: every mission's reference to a player points at that mission's own player after a continue.
        # Slot 2's story copy holds its own player object (taken out: its new one, by the session's MD) and player 1's
        # ship (written anew in the copy: slot 2's ship); tools/dev/native_gate_player_refs.py has the cases.
        story = ['<script id="314" name="GS_Terran1_P2">', '<cue id="20" name="Start" state="complete">', '<vars>',
                 '<value name="$Player" type="component" value="[0x160455]"/>',
                 '<value name="$CurrentPlayerShip" type="component" value="[0x69534]"/>', '</vars>', '</cue>', '</script>']
        text = save_text(2).replace('<md>\n', '<refs type="list">\n<ref id="40"/>\n</refs>\n<md>\n' + '\n'.join(story) + '\n')
        logs = []
        # no game data of this PC (game_data_root finds X4 through the Windows registry): the same on every machine
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, calls = self.prepare(self.milestone(text), log=logs.append)
        self.assertEqual(result['outcome'], 'ready')
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            copy = f.read()
        doc = ET.fromstring(copy)
        self.assertIn('<value name="$CurrentPlayerShip" type="component" value="[0x3ce11]"/>', copy)
        self.assertEqual([v.get('name') for v in doc.find('md').find('vars')], ['$X4LAN_RefCues', '$X4LAN_RefSlots', '$X4LAN_RefVars',
                                                                               '$X4LAN_RefWant', '$X4LAN_RefShips', '$X4LAN_RefReset'])
        refs = json.loads((self.root / 'new/session.json').read_text())['continue']['refs']
        self.assertEqual((refs['vars'], refs['slots'], refs['entries'], refs['ships']), (['$Player', '$CurrentPlayerShip'], [2], 2, 0))
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['continue']['missions'], [])
        rows = (self.root / 'new/player-refs.txt').read_text().splitlines()
        self.assertEqual(rows[-1], 'PLAYER_REFS findings=2 other:save=1 removed:md=1 own=0 ours=0')
        self.assertTrue(any(line.startswith('player references: PLAYER_REFS findings=2') for line in logs), logs)

    def test_x4s_own_active_mission_of_another_player_is_taken_off(self):
        # The user's save of 7 Dec: X4's one saved active mission (player 1's after the continue) was player 2's cadet story,
        # and player 1's HUD led to player 2's satellite. The copy holds no active mission then; player 2's own comes back
        # from its slot row (the probe's CONTINUE_ACTIVE). Player 1's own or nobody's stays as saved.
        story = ['<script id="314" name="GS_Terran1_P2">', '<cue id="20" name="Start" state="complete">', '</cue>', '</script>']
        for active, cut in ((20, True), (99, False)):
            missions = ['<missions>', '<mission id="20"%s priority="3"/>' % (' active="1"' if active == 20 else ''),
                        '<mission id="99"%s/>' % (' active="1"' if active == 99 else ''), '</missions>']
            text = save_text(2).replace('<md>\n', '<md>\n' + '\n'.join(story) + '\n').replace('</md>\n', '</md>\n' + '\n'.join(missions) + '\n')
            logs = []
            if (self.root / 'new').exists():
                shutil.rmtree(self.root / 'new')
            result, _ = self.prepare(self.milestone(text), log=logs.append)
            self.assertEqual(result['outcome'], 'ready')
            with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
                copy = f.read()
            block = json.loads((self.root / 'new/session.json').read_text())['continue']
            self.assertEqual(block['missions'], [2, 0])
            self.assertEqual(block['mission_keys'], [['-', ''], ['-', '']])   # the probe's key of each (no type, no name here)
            if cut:
                self.assertIn('<mission id="20" priority="3"/>', copy)
                self.assertNotIn('active="1"', copy)
                self.assertTrue(any(line.startswith("active mission: X4's own active mission (mission 1 of the save) is player 2's")
                                    for line in logs), logs)
            else:
                self.assertIn('<mission id="99" active="1"/>', copy)
                self.assertFalse(any(line.startswith('active mission:') for line in logs), logs)

    SUIT_ROWS = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                 '2': {'player': '0000000000160455', 'ship': '00000000001968fd', 'walking': False,   # the probe's row: the suit
                       'inventory': [{'ware': 'weapon_gen_spacesuit_repairlaser_01_mk1', 'amount': 1}], 'research': [],
                       'active': [4, 'plot']}}

    def test_the_lookup_by_id_gives_the_session_the_walks_give(self):
        """Seated, in the suit, player 1 on foot: the session.json of the walks of the save, and no walk made for it."""
        for text in (save_text(2), save_text(2, slot2_suit=True), save_text(2, p1_in_ship=False, p1_last='[0x69534]')):
            sessions, path = [], self.milestone(text)
            for on in ('0', '1'):
                rows = []
                with mock.patch.dict(os.environ, {milestone.LOOK_SWITCH: on}):
                    self.prepare(path, log=rows.append)
                self.assertTrue(any('looked up' if on == '1' else 'walked' in r for r in rows), rows)
                self.assertFalse([r for r in rows if 'is walked for them' in r])
                sessions.append(dict(json.loads((self.root / 'new/session.json').read_text()), snapshot=None))   # a gzip has its time
                shutil.rmtree(self.root / 'new')
            self.assertEqual(*sessions)

    def test_dlc_the_save_lacks_are_taken_in_by_player_1s_x4_alone(self):
        """x4ls continue --add-dlc (26 Dec): a load makes what a DLC brings unlike on two PCs (game.leave_out_for), so one X4
        takes it in, the other places open, and everybody continues from the save it makes."""
        from lockstep.launcher import game
        with_dlcs = lambda text, *names: text.replace('</info>', '<patches>\n' + ''.join(
            f'<patch extension="{name}" version="900" name="{name}"/>\n' for name in names) + '</patches>\n</info>', 1)
        packs = ('ego_dlc_mini_02', 'ego_dlc_mini_01')
        for name in ('ego_dlc_split', 'ego_dlc_boron', *packs):
            (self.root / 'X4/extensions' / name).mkdir(parents=True)
            (self.root / 'X4/extensions' / name / 'content.xml').write_text(f'<content id="{name}" version="900">', encoding='utf-8')
        path, rows = self.milestone(with_dlcs(save_text(2), 'ego_dlc_split')), []
        before = path.read_bytes()
        with mock.patch.object(game, 'NOT_IN_VIEWS', game.NEVER_RUN):
            _, calls = self.prepare(path)   # as ever: what the save lacks stays out
            self.assertEqual(game.leave_out_for(self.root / 'new' / milestone.SESSION_SAVE, self.root / 'X4', rows.append),
                             ('ego_dlc_boron', *sorted(packs)))
            self.assertFalse((self.root / 'new' / game.ADD_FILE).exists())
            self.assertNotIn('--open', calls[0])
            shutil.rmtree(self.root / 'new')
            _, calls = self.prepare(path, add_dlcs=packs)
            self.assertEqual(game.leave_out_for(self.root / 'new' / milestone.SESSION_SAVE, self.root / 'X4', rows.append), ('ego_dlc_boron',))
            shutil.rmtree(self.root / 'X4/extensions/ego_dlc_mini_02')
            with self.assertRaisesRegex(SystemExit, 'cannot be taken in'):
                game.leave_out_for(self.root / 'new' / milestone.SESSION_SAVE, self.root / 'X4', rows.append)
        self.assertEqual(game.added_dlcs(self.root / 'new' / milestone.SESSION_SAVE), tuple(sorted(packs)))
        self.assertEqual(calls[0][calls[0].index('--open') + 1], '2')   # nobody but player 1 is there
        self.assertEqual((path.read_bytes(), game.added_dlcs(path)), (before, ()))   # the older save stays as it is

    def test_dlc_come_only_into_a_save_with_everybody_in_their_own_seat(self):
        """A player who is away while the DLC is taken in begins in their own ship's seat: a room or the suit would be lost."""
        text = save_text(2).replace('</info>', '<patches>\n<patch extension="ego_dlc_mini_02" version="900" name="Envoy"/>\n</patches>\n</info>', 1)
        seated = json.loads(json.dumps(self.SUIT_ROWS))
        seated['2']['ship'] = '000000000003ce11'
        walks = json.loads(json.dumps(seated))
        walks['2']['walking'] = True
        host = json.loads(json.dumps(seated))
        host['1']['walking'] = True
        suit = save_text(2, slot2_suit=True).replace('</info>', '<patches>\n</patches>\n</info>', 1)
        for what, save, slots, add, why in (
                ('on foot', text, walks, ('ego_dlc_mini_01',), 'player 2 was on foot'),
                ('the host on foot', text, host, ('ego_dlc_mini_01',), 'player 1 was on foot'),
                ('in the suit', suit, self.SUIT_ROWS, ('ego_dlc_mini_01',), 'player 2 was out in the spacesuit'),
                ('there already', text, seated, ('ego_dlc_mini_02',), 'has Envoy Pack already'),
                ('another DLC', text, seated, ('ego_dlc_terran', 'ego_dlc_mini_01'), 'Cradle of Humanity cannot be added'),
                ('no row', text, {'1': seated['1']}, ('ego_dlc_mini_01',), 'player 2 was somewhere the save does not say'),
                ('a save that names none', save_text(2).replace('</info>', ''), seated, ('ego_dlc_mini_01',), 'does not say which DLC')):
            with self.subTest(what):
                shutil.rmtree(self.root / 'new', ignore_errors=True)
                with self.assertRaisesRegex(milestone.ContinueError, why):
                    self.prepare(self.milestone(save, slots), add_dlcs=add)
                self.assertFalse((self.root / 'new/dlc-add.json').exists())

    def test_a_process_of_its_own_gives_the_same_refusal_and_its_end_the_same_continue(self):
        path = self.milestone()
        bad = dict(milestone=path, gate_dll=self.root / 'gate.dll', out=self.root / 'new', players=9)
        with self.assertRaises(milestone.ContinueError) as here:
            milestone.prepare(milestone.ContinueOptions(**bad), log=lambda *_: None)
        rows = []
        with self.assertRaises(milestone.ContinueError) as apart:   # a real process
            milestone.prepare_apart(milestone.ContinueOptions(**bad), log=rows.append)
        self.assertEqual(str(apart.exception), str(here.exception))
        self.assertTrue(any('in a process of its own' in r for r in rows), rows)
        ended = []

        def dies(command, **options):
            ended.append(command)
            return subprocess.Popen([sys.executable, '-c', 'raise SystemExit(3)'], **options)
        with mock.patch.object(milestone, 'prepare', lambda o, log: {'outcome': 'ready'}):
            self.assertEqual(milestone.prepare_apart(milestone.ContinueOptions(**bad), log=rows.append, popen=dies), {'outcome': 'ready'})
        self.assertEqual(len(ended), 1)
        self.assertTrue(any('gave no session' in r and 'prepared here' in r for r in rows), rows)

    def test_a_player_out_in_the_spacesuit_is_in_it_again(self):
        # 6 Dec 2026, the user: a save resumes every player exactly where they were (until then: in the ship the suit left).
        # live 3 Dec 2026 (0.25.2): "slot 2: ship 00000000001968fd is not a ship of the save (spacesuit)", a cadet milestone
        # saved while player 2 repaired a satellite in his suit (synthetic save of that shape, no X4)
        result, _ = self.prepare(self.milestone(save_text(2, slot2_suit=True), slots=self.SUIT_ROWS))
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls'], {'2': '00000000001968fd'})          # the suit itself
        self.assertEqual((session['slots']['2']['ship'], session['slots']['2']['sector']),
                         ('ship_ter_s_fighter_01_a_macro', 'cluster_23_sector001_macro'))
        self.assertEqual(session['continue']['slots']['2'],
                         {'inventory': [{'ware': 'weapon_gen_spacesuit_repairlaser_01_mk1', 'amount': 1}], 'active': [4, 'plot'],
                          'suit': '000000000003ce11'})                         # the ship it left (lastcontrolled): its way home
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            text = f.read()
        ET.fromstring(text)
        self.assertEqual(text.count('<component class="player"'), 1)         # player 2 taken out of the suit
        self.assertNotIn('0x160456', text)
        self.assertIn('id="[0x1968fd]"', text)                               # the suit stays (the save names it elsewhere)...
        self.assertIn('<position x="303.732" y="-4.261" z="-7.088"/>', text)  # ...at its place...
        self.assertNotIn('refobject="[0x3ce11]" player="1"', text)           # ...with no PlayerController and nobody in it
        self.assertNotIn('-0.971912', text)
        self.assertEqual(text.count('class="player">'), 1)                   # X4's own player's ship keeps its own
        self.assertNotIn('<linear z="-41.5"/>', text)                         # the ship it left starts at rest
        self.assertIn('<movement forceposition="0" class="navigation">', text)
        state = json.loads((self.root / 'new/continued-from.json').read_text())
        self.assertEqual((state['slots']['2']['suit'], state['slots']['2']['home']), ('00000000001968fd', '000000000003ce11'))
        self.assertIn('000000000003ce11', state['flight']['ships'])

    def test_one_player_keeps_the_same_suit_and_home_across_block_boundaries(self):
        lines = milestone.tools_lines()
        blocks = lines.blocks
        path = self.milestone(save_text(2, slot2_suit=True).replace('\n', '\r\n'))
        reference = self.root / 'reference.xml.gz'
        expected = milestone.one_player(path, reference)
        self.assertEqual(expected[0], '0000000000069539')
        self.assertEqual(expected[1]['0000000000160455']['home'], '000000000003ce11')
        for size in (1, 17, 256):
            with self.subTest(size=size), mock.patch.object(lines, 'blocks', lambda p: blocks(p, size)):
                output = self.root / f'copy{size}.xml.gz'
                self.assertEqual(milestone.one_player(path, output), expected)
                self.assertEqual(gzip.decompress(output.read_bytes()), gzip.decompress(reference.read_bytes()))

    def test_a_suit_without_its_ship_names_the_start_ship_or_none(self):
        # no lastcontrolled: the slot's ship of the session's start, when it is in the save and the players'
        first = dict(json.loads(json.dumps(FIRST)), hulls={'2': '000000000003ce11'})
        self.prepare(self.milestone(save_text(2, slot2_suit=True, left=None), slots=self.SUIT_ROWS, session=first))
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((session['hulls'], session['continue']['slots']['2']['suit']), ({'2': '00000000001968fd'}, '000000000003ce11'))
        # 27 Dec: behind every load a player 2 out in the suit had no way home (CONTINUE_PLACE suit home=-): their player object
        # is off X4's tree, and the start's ship is another load's. The row says the ship they left.
        self.setUp()
        rows = json.loads(json.dumps(self.SUIT_ROWS))
        rows['2']['left'] = '000000000003ce11'
        self.prepare(self.milestone(save_text(2, slot2_suit=True, left=None), slots=rows))
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((session['hulls'], session['continue']['slots']['2']['suit']), ({'2': '00000000001968fd'}, '000000000003ce11'))
        # neither: the ship it left is X4's own player's (another slot's) and the start's ship is not in the save
        for left in ('[0x69534]', None):   # in its suit all the same, with no ship to go home to
            self.setUp()
            self.prepare(self.milestone(save_text(2, slot2_suit=True, left=left), slots=self.SUIT_ROWS))
            session = json.loads((self.root / 'new/session.json').read_text())
            self.assertEqual((session['hulls'], session['continue']['slots']['2']['suit']), ({'2': '00000000001968fd'}, ''))

    @staticmethod
    def figure(k, time, walks, room, x='1.5', yaw='1.5707963', px=None):
        values = {'$slot': k, '$walks': walks, '$room': room, '$body': '[0x9]', '$polls': 7, '$yaw': yaw, '$x': x, '$y': '0.25', '$z': '-2', '$px': px}
        return [f'<cue id="9" state="complete" time="{time}">', '<vars>'] + [
            f'<value name="{n}" type="x" value="{v}"/>' if v not in (None, 0) else f'<value name="{n}" type="x"/>' for n, v in values.items()
            if n != '$px' or v is not None] + ['</vars>', '</cue>']

    def walking(self, *figures, room='[0x69538]'):
        """Slot 2 walking at the save (its player object parked: not in it), with those figures in our MD."""
        text = save_text(1).replace('<script id="313" name="X4LAN_UiReplay">\n', '<script id="313" name="X4LAN_UiReplay">\n'
                                    + ''.join(line + '\n' for f in figures for line in f))
        rows = json.loads(json.dumps(self.SUIT_ROWS))
        rows['2'].update(ship='000000000003ce11', walking=True)
        return self.milestone(text, slots=rows)

    def test_a_player_on_foot_stands_where_it_stood(self):
        # 6 Dec 2026, the user: saved standing in the ship he had claimed, he sat in his own fighter again. The room here is a
        # cockpit of another ship; the newest figure of the slot counts, and the player's last place over the figure's last aim
        path = self.walking(self.figure(1, 5, 1, '[0x3ce18]'), self.figure(2, 820.7, 1, '[0x69538]', px='1.25'), self.figure(2, 18.1, 1, '[0x3ce18]'))
        self.prepare(path)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls'], {'2': '000000000003ce11'})          # its own ship stays its ship
        self.assertEqual(session['continue']['slots']['2']['foot'],
                         {'room': '0000000000069538', 'x': 1.25, 'y': 0.25, 'z': -2.0, 'fx': 1.0, 'fz': 0.0})
        line, = milestone.tools()[1].continue_lines(session)
        self.assertIn("foot={room='0000000000069538',x=1.25,y=0.25,z=-2.0,fx=1.0,fz=0.0}", line)

    def test_a_walkers_place_is_the_rows_not_the_figures(self):
        # 25 Dec 2026: the figure can lag behind its player: here it is in slot 2's own cockpit still, the player in slot 1's
        at = {'room': '0000000000069538', 'x': 0.5, 'y': 0.0, 'z': -1.5, 'fx': 0.0, 'fz': 1.0}
        for figures, told in (((self.figure(2, 9, 1, '[0x3ce18]'),), True), ((self.figure(2, 9, 1, '[0x69538]'),), False), ((), False)):
            for switch in ('1', '0'):   # both readers of the save
                self.setUp()
                path = self.walking(*figures)
                sidecar = path.with_name(NAME + '.json')
                data = json.loads(sidecar.read_text())
                data['slots']['2']['stands'] = at
                sidecar.write_text(json.dumps(data))
                logs = []
                with mock.patch.dict(milestone.os.environ, {milestone.LOOK_SWITCH: switch}):
                    self.prepare(path, log=logs.append)
                self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['continue']['slots']['2']['foot'], at)
                self.assertEqual(any('in room 0000000000069538 again (its figure was in room 000000000003ce18)' in line for line in logs), told, logs)

    def aboard(self, *figures):
        path = self.walking(*figures)
        sidecar = path.with_name(NAME + '.json')
        data = json.loads(sidecar.read_text())
        data['slots']['2'].update(walking=False, aboard={'post': 'gunnercontrol', 'room': '0000000000069538'})
        sidecar.write_text(json.dumps(data))
        return path

    def test_a_player_at_a_post_aboard_another_ship_is_there_again(self):
        # the figure's last place in that room; none there (a figure elsewhere, or none): the post needs no place
        for figures, x in (((self.figure(2, 9, 0, '[0x69538]', px='1.25'),), 1.25), ((self.figure(2, 9, 0, '[0x3ce18]'),), 0.0), ((), 0.0)):
            self.setUp()
            self.prepare(self.aboard(*figures))
            session = json.loads((self.root / 'new/session.json').read_text())
            foot = session['continue']['slots']['2']['foot']
            self.assertEqual((session['hulls'], foot['room'], foot['post'], foot['x']), ({'2': '000000000003ce11'}, '0000000000069538', 'gunnercontrol', x))

    def test_the_slot_row_of_a_post_aboard_another_ship(self):
        line = (f'[X4LAN] NATIVE_GATE SAVE_SLOT name={NAME} tick=541 slot=2 player=1 ship=2 walking=0 inventory=none research=- '
                                     'active=- chat=- post=- aboard=gunnercontrol:256679 at=516')
        match = saves.SAVE_SLOT.search(line)
        self.assertEqual(match.groups()[-3:], ('-', 'gunnercontrol:256679', None))
        self.assertEqual(saves.SAVE_SLOT.search(line.replace(' aboard=gunnercontrol:256679', '')).groups()[-3:], ('-', None, None))   # an older row
        self.assertEqual(saves.SAVE_SLOT.search(line.replace(' at=516', ' left=249361 at=516')).groups()[-2:], ('gunnercontrol:256679', '249361'))

    def test_a_save_with_player_1_on_foot_continues_as_saved(self):
        # 7 Dec: the session starts with player 1 walking where it stood (the gate's pfoot_walking_start)
        rows = json.loads(json.dumps(self.SUIT_ROWS))
        rows['1']['walking'], rows['2']['ship'] = True, '000000000003ce11'
        game = {'id': '0123456789abcdef', 'played_ticks': 7200, 'tick_hz': 60}
        logs = []
        with mock.patch.dict(os.environ, {'X4LS_P1_FOOT_SAVES': '1'}):
            result, _ = self.prepare(self.milestone(slots=rows, game=game), log=logs.append)
        self.assertEqual(result['outcome'], 'ready')
        self.assertFalse(any('player 1 was on foot' in line for line in logs), logs)

    @mock.patch.dict(os.environ, {'X4LS_P1_FOOT_SAVES': '0'})
    def test_a_save_with_player_1_on_foot_continues_the_one_before_it(self):
        # the rule before 7 Dec, kept behind X4LS_P1_FOOT_SAVES=0
        rows = json.loads(json.dumps(self.SUIT_ROWS))
        rows['1']['walking'], rows['2']['ship'] = True, '000000000003ce11'
        game = {'id': '0123456789abcdef', 'played_ticks': 7200, 'tick_hz': 60}
        with self.assertRaisesRegex(SystemExit, 'player 1 was on foot at this save.*no earlier save of this game'):
            self.prepare(self.milestone(slots=rows, game=game))
        self.setUp()
        path = self.milestone(game=dict(game, played_ticks=3600))                    # the newest that can: this one
        good = path.with_name('good-t3600.xml.gz')
        path.rename(good)
        data = json.loads(path.with_name(NAME + '.json').read_text())
        for name, change in (('good-t3600', {}), ('other-t5000', {'game': dict(game, id='f' * 16, played_ticks=5000)}),   # another game
                             ('later-t9000', {'game': dict(game, played_ticks=9000)}),                                     # after it
                             ('foot-t6000', {'game': dict(game, played_ticks=6000), 'slots': rows}),                       # on foot too
                             ('lost-t7000', {'game': dict(game, played_ticks=7000), 'file': 'gone.xml.gz'})):              # its file is gone
            path.with_name(name + '.json').write_text(json.dumps({**data, 'file': good.name, 'name': name, **change}))
        logs = []
        result, _ = self.prepare(self.milestone(slots=rows, game=game), log=logs.append)
        self.assertEqual((result['outcome'], result['milestone']), ('ready', 'good-t3600'))
        self.assertTrue(any('player 1 was on foot' in line and 'Continuing good-t3600.xml.gz instead, saved 1.0 minutes of play earlier' in line
                            for line in logs), logs)

    def test_the_saved_figures_end_and_the_save_keeps_its_lines(self):
        # live 6 Dec: a saved figure of player 2 went on as player 1's and stood in player 1's cockpit, one more per continue
        other = ['<cue id="8" time="3">', '<vars>', '<value name="$slot" type="x" value="2"/>', '<value name="$walks" type="x" value="1"/>', '</vars>', '</cue>']
        path = self.walking(self.figure(1, 5, 0, None), self.figure(2, 18.1, 1, '[0x3ce18]'), self.figure(2, 820.7, 1, '[0x69538]'), other)
        with gzip.open(path, 'rb') as f:
            before = f.read().splitlines(keepends=True)
        after = list(milestone.figures_off(before))
        self.assertEqual(len(after), len(before))                             # the player references' edits count lines
        changed = [(a, b) for a, b in zip(before, after) if a != b]
        self.assertEqual(len(changed), 5)                                     # three $slot, two $walks (one has none)
        for a, b in changed:
            self.assertRegex(a, rb'name="\$(slot|walks)"')
            self.assertEqual(b, a.replace(re.search(rb' value="[^"]*"', a).group(0), b''))
        self.prepare(path)
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            text = f.read()
        ET.fromstring(text)
        self.assertEqual(text.count('<value name="$slot" type="x" value="2"/>'), 1)   # another cue's stays
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['continue']['slots']['2']['foot']['room'], '0000000000069538')

    def test_a_player_on_foot_without_a_place_sits_in_its_ship(self):
        for figures in ((), (self.figure(2, 9, 0, '[0x69538]'),), (self.figure(2, 9, 1, None),),   # none; seated by then; no room
                        (self.figure(2, 9, 1, '[0xdead]'),), (self.figure(2, 9, 1, '[0x69534]'),)):   # a room not in the save; a ship
            self.setUp()
            logs = []
            self.prepare(self.walking(*figures), log=logs.append)
            two = json.loads((self.root / 'new/session.json').read_text())['continue']['slots']['2']
            self.assertEqual((two.get('foot'), two['put_back']), (None, 'no_room'))
            self.assertTrue(any('no place in the save: seated again' in line for line in logs), logs)

    def in_a_ship(self, owner, station=False, size='m', flown=False):
        """Slot 2 on foot in the room [0x78] of a trader of `owner` that is docked at a station; station: in the station's
        own room, beside that trader; flown: the trader is slot 2's own ship."""
        room = ['<component class="room" macro="room_gen_corridor_01_macro" id="[0x78]">', '</component>']
        ship = [f'<component class="ship_{size}" macro="ship_arg_{size}_trans_container_01_a_macro"' + (f' owner="{owner}"' if owner else '') + ' id="[0x77]">',
                '<connections>', '<connection connection="rooms">', *([] if station else room), '</connection>', '</connections>', '</component>']
        docked = ['<component class="station" macro="station_arg_wharf_01_macro" owner="argon" id="[0x70]">', '<connections>',
                  '<connection connection="docks">', '<component class="dockingbay" macro="dockingbay_01_macro" id="[0x71]">', '<connections>',
                  '<connection connection="ships">', *ship, '</connection>', '</connections>', '</component>', *(room if station else []),
                  '</connection>', '</connections>', '</component>']
        path = self.walking(self.figure(2, 9, 1, '[0x78]'))
        with gzip.open(path, 'rt', encoding='utf-8') as f:
            text = f.read()
        text = text.replace('<connection connection="ships">\n', '<connection connection="ships">\n' + '\n'.join(docked) + '\n', 1)
        rows = json.loads(path.with_name(NAME + '.json').read_text())['slots']
        if flown:
            rows['2']['ship'] = '0000000000000077'
        return self.milestone(text, slots=rows)

    def test_a_player_on_foot_in_a_ship_of_the_game_sits_in_its_own(self):
        # 25 Dec 2026: behind a load a player stood in a small ship with an NPC at its helm, which took off with them and put
        # them out at the next dock: a stranger's, nobody's
        for owner, why in (('argon', 'stranger'), (None, 'stranger')):
            self.setUp()
            logs = []
            self.prepare(self.in_a_ship(owner), log=logs.append)
            session = json.loads((self.root / 'new/session.json').read_text())
            two = session['continue']['slots']['2']
            self.assertNotIn('foot', two)
            self.assertEqual((two['put_back'], session['hulls']['2']), (why, '000000000003ce11'))
            self.assertTrue(any(f'was on foot in ship_arg_m_trans_container_01_a_macro of {owner or "nobody"}: seated in its own ship'
                                in line for line in logs), logs)
            line, = milestone.tools()[1].continue_lines(session)
            self.assertIn(f"put_back='{why}'", line)
        # any ship of the players', whoever flies it (refused in a small one from 25 to 30 Dec), a stranger's station: in that room again
        for owner, form in (('player', {}), ('x4lan_player2', {'size': 's'}), ('x4lan_player3', {}), ('player', {'size': 'xl'}), ('x4lan_player2', {'size': 'l'}),
                            ('player', {'flown': True}), ('argon', {'station': True})):
            self.setUp()
            self.prepare(self.in_a_ship(owner, **form))
            two = json.loads((self.root / 'new/session.json').read_text())['continue']['slots']['2']
            self.assertEqual((two['foot']['room'], two.get('put_back')), ('0000000000000078', None))

    def test_a_periodic_save_with_its_sidecar_continues(self):
        """x4ls play writes a sidecar beside every periodic save (the rows the probe wrote when it armed): x4ls continue --save."""
        runs = self.root / 'run/saves'
        profile = self.root / 'profile1/save'
        (profile / 'mpsave').mkdir(parents=True)
        with gzip.open(profile / 'mpsave/s18000.xml.gz', 'wb') as f:
            f.write(save_text(2).encode())
        body = (profile / 'mpsave/s18000.xml.gz').read_bytes()
        # A current story copy goes through the periodic sidecar and continue without being rebuilt on the host.
        copies = milestone.tools()[3].plot_copies
        data = self.root / 'gamedata'
        (data / 'ego_dlc_terran/md').mkdir(parents=True)
        (data / 'ego_dlc_terran/md/gs_terran1.xml').write_text(CADET_STEPS, encoding='utf-8')
        first = json.loads(json.dumps(FIRST))
        plots = copies.story_entries(CADET, 'x4ep1_gamestart_terran1', 2, data)
        self.assertEqual(plots[0]['watch'], 7)
        first['slots']['2']['plots'] = plots
        keeper = saves.Collector(runs, keep=2, log=lambda *_: None, context={'session': first, 'recipe': dict(RECIPE)})
        for row in (slot_row(18000, 1, int('69539', 16), int('69534', 16)).replace(NAME, 'periodic-t18000'),
                    slot_row(18000, 2, int('160455', 16), int('3ce11', 16), 'weapon_x:5').replace(NAME, 'periodic-t18000'),
                    f'[X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick=18000 file=mpsave/s18000.xml.gz bytes={len(body)} '
                    f'sha256={hashlib.sha256(body).hexdigest()} ms=2900 at=18001'):
            self.assertTrue(keeper.line(1, row, profile))
        keeper.poll()
        sidecar = json.loads((runs / 'c1-t18000.json').read_text())
        self.assertEqual((sidecar['kind'], sidecar['name'], sidecar['tick'], sidecar['prepared']), ('periodic', 'c1-t18000', 18000, True))
        with mock.patch.object(milestone, 'game_data_root', side_effect=AssertionError('current copy rebuilt')), \
                mock.patch.dict(milestone.os.environ, {'X4LS_HQ_PLOTS': '0'}):   # that asks this PC's game data once: test_two_headquarters.py
            _, calls = self.prepare(runs / 'c1-t18000.xml.gz')
        # The new-session default must not replace the 10-minute interval written by the earlier session.
        cmd = calls[0]
        self.assertEqual(cmd[cmd.index('--save-every') + 1], '10.0')
        session = json.loads((self.root / 'new/session.json').read_text())
        continued = session['slots']['2']['plots']
        self.assertEqual(continued, plots)
        self.assertIn('PLAYER_RELISTEN slot=2', copies.generate(continued, data)[plots[0]['target']])
        block = session['continue']
        self.assertEqual((block['name'], block['kind'], block['slots']), ('c1-t18000', 'periodic', {'2': {'inventory': [{'ware': 'weapon_x', 'amount': 5}]}}))

    def test_a_save_without_a_sidecar_continues_with_its_session(self):
        """A periodic save of a build before 25 Nov: --session and --overlay stand in for the sidecar; slot 2 from its saved
        player object (the one taken out), the stories from the session (claimed again by their roots' names)."""
        path = self.root / 'c3-t18000.xml.gz'
        with gzip.open(path, 'wb') as f:
            f.write(save_text(2).encode())
        (self.root / 'session.json').write_text(json.dumps(FIRST))
        (self.root / 'first-overlay').mkdir()
        (self.root / 'first-overlay/play-recipe.json').write_text(json.dumps(RECIPE))
        with self.assertRaisesRegex(SystemExit, 'no sidecar'):
            self.prepare(path)
        self.setUp()
        path = self.root / 'c3-t18000.xml.gz'
        with gzip.open(path, 'wb') as f:
            f.write(save_text(2).encode())
        (self.root / 'session.json').write_text(json.dumps(FIRST))
        (self.root / 'first-overlay').mkdir()
        (self.root / 'first-overlay/play-recipe.json').write_text(json.dumps(RECIPE))
        self.prepare(path, session=self.root / 'session.json', overlay=self.root / 'first-overlay')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((session['hulls'], session['continue']['name'], session['continue']['tick']), ({'2': '000000000003ce11'}, 'c3-t18000', 18000))
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'software_scannerobjectmk3', 'amount': 1}, {'ware': 'weapon_x', 'amount': 3}])

    def test_story_copies_made_before_give_their_waiting_steps_the_players_new_objects(self):
        """3 Dec, 0.25.2 (three players on the cadet start, continued from a save): slot 3's copy waited in "fly to the
        wreck" (LIB_Generic.ApproachObject_Handler on player.entity) at the save; the continue took slot 3's player object
        out, and the step watched an object that was gone. The continue makes a session's entries of before 3 Dec again
        with the copy's step watch (native_gate_plot_copies.watched), from this PC's game data (synthetic here)."""
        _, _, _, session_start = milestone.tools()
        copies = session_start.plot_copies
        data = self.root / 'gamedata'
        (data / 'ego_dlc_terran/md').mkdir(parents=True)
        (data / 'ego_dlc_terran/md/gs_terran1.xml').write_text(CADET_STEPS, encoding='utf-8')
        [new] = copies.story_entries(CADET, 'x4ep1_gamestart_terran1', 2, data)
        old = {k: v for k, v in new.items() if k != 'watch'}   # as a launcher before 3 Dec made it
        tree, _ = copies.stock_tree(data, CADET)
        old['sha256'] = copies.sha256_text(copies.copy_text(tree, 'GS_Terran1', 'Start', 2, None, None, 'x4ep1_gamestart_terran1'))
        self.assertNotEqual(old['sha256'], new['sha256'])
        first = json.loads(json.dumps(FIRST))
        first['slots']['2']['plots'] = [old]
        path = self.milestone(session=first)
        said = []
        self.prepare(path, log=said.append, gamedata=data)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['slots']['2']['plots'], [new])
        self.assertIn('X4LAN_StepWatch', copies.generate(session['slots']['2']['plots'], data)[new['target']])
        self.assertTrue(any(line.startswith('story copies: GS_Terran1_P2 made again with the step watch') for line in said), said)
        # game data that does not make the session's own copy (none here): the entry as it was, and said so
        shutil.rmtree(self.root / 'new')
        said.clear()
        self.prepare(path, log=said.append, gamedata=self.root / 'no-gamedata')
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['slots']['2']['plots'], [old])
        self.assertTrue(any(line.startswith('story copies: GS_Terran1_P2: ') and line.endswith('kept as made (a step that waited '
                                                                                                 'at the save keeps the old player object)')
                            for line in said), said)
        # without a folder given: the launcher's cache as the clients left it, else unpacked from the installed game
        shutil.rmtree(self.root / 'new')
        (data / 'catalogs.json').write_text('[]')
        with mock.patch.dict(os.environ, {'X4LS_GAMEDATA': str(data)}):
            self.prepare(path)
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['slots']['2']['plots'], [new])
        said.clear()
        with mock.patch.dict(os.environ, {'X4LS_GAMEDATA': str(self.root / 'no-gamedata')}),                 mock.patch('lockstep.launcher.game.find_install', side_effect=SystemExit('no X4 here')):
            self.assertIsNone(milestone.game_data_root(log=said.append))
        self.assertEqual(said, ['story copies: no game data on this PC (no X4 here)'])
        # a session's entries made since 3 Dec need nothing (and no game data); nor do entries that are no copies' at all
        for plots in ([new], FIRST['slots']['2']['plots']):
            shutil.rmtree(self.root / 'new')
            first['slots']['2']['plots'] = plots
            said.clear()
            with mock.patch.object(milestone, 'game_data_root', side_effect=AssertionError('game data asked')), \
                    mock.patch.dict(milestone.os.environ, {'X4LS_HQ_PLOTS': '0'}):
                self.prepare(self.milestone(session=first), log=said.append)
            self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['slots']['2']['plots'], plots)
            self.assertFalse(any(line.startswith('story copies') and 'made again' in line for line in said), said)
        # Both older watches lack the listener reset. Verify each copy in its original form before upgrading it.
        for form in (1, 2):
            with self.subTest(form=form):
                tree, _ = copies.stock_tree(data, CADET)
                text = copies.copy_text(tree, 'GS_Terran1', 'Start', 2, module='x4ep1_gamestart_terran1', watch=form)
                previous = dict(new, watch=form, sha256=copies.sha256_text(text))
                self.assertNotEqual(previous['sha256'], new['sha256'])
                shutil.rmtree(self.root / 'new')
                first['slots']['2']['plots'] = [previous]
                said.clear()
                self.prepare(self.milestone(session=first), log=said.append, gamedata=data)
                self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['slots']['2']['plots'], [new], said)
                self.assertTrue(any(line.startswith('story copies: GS_Terran1_P2 made again with the step watch') for line in said), said)

    def test_player1_walking_on_a_station_continues(self):
        """The owner's desync save of 9 Dec: player 1 walked in a station's corridor, its ship docked there. The session
        starts with X4's player where it stood; slot 1's ship is the one it last controlled (lastcontrolled)."""
        said = []
        self.prepare(self.milestone(save_text(2, p1_in_ship=False, p1_last='[0x69534]')), log=said.append)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((session['player_ship'], session['player_macro'], session['player_sector']),
                         ('0000000000069534', 'ship_arg_s_scout_01_a_macro', 'cluster_23_sector001_macro'))
        self.assertTrue(any('slot 1 walks where it stood (room 0000000000000078)' in line for line in said), said)
        with gzip.open(self.root / 'new' / milestone.SESSION_SAVE, 'rt', encoding='utf-8') as f:
            text = f.read()
        self.assertIn('<component class="room" macro="room_ter_corridor_01_macro" connection="space" id="[0x78]">', text)
        self.assertIn('id="[0x69539]"', text)   # X4's own player stays in the room: never moved into its ship

    STATION = '<component class="station" macro="station_macro" owner="argon" id="[0x77]">'

    def walks_aboard(self, owner, last, row='0000000000069534', walking=True, own='player', **options):
        """(session, saved text, log) of a continue whose player 1 walks in a room of a ship of `owner`."""
        self.setUp()
        text = save_text(2, p1_in_ship=False, p1_last=last, p1_place=('room', 'room_bor_corridor_01_macro'))
        self.assertEqual(text.count(self.STATION), 1)
        text = text.replace(self.STATION, f'<component class="ship_l" macro="ship_bor_l_carrier_01_a_macro" owner="{owner}" id="[0x77]">')
        text = text.replace('macro="ship_arg_s_scout_01_a_macro" owner="player"', f'macro="ship_arg_s_scout_01_a_macro" owner="{own}"')
        rows = {'1': {'player': '0000000000069539', 'ship': row, 'walking': walking, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': []}}
        said = []
        self.prepare(self.milestone(text, slots=rows), log=said.append, **options)
        with gzip.open(self.root / 'new' / milestone.SESSION_SAVE, 'rt', encoding='utf-8') as f:
            return json.loads((self.root / 'new/session.json').read_text()), f.read(), said

    def test_player1_walking_aboard_an_npc_ship_keeps_its_own_ship(self):
        """GitHub issue 47 (24 Dec): the host walked aboard a story's Boron carrier at the save; the continue made the carrier
        slot 1's ship and so the players'. The carrier stays the Boron's, slot 1's ship is the one it last flew."""
        for look in ('', '0'):   # the lookup by ID and the walks of the save
            for last, row in (('[0x69534]', '0000000000069534'), (None, '0000000000069534'), ('[0x69534]', None),
                              ('[0x3ce11]', '0000000000069534'),    # it last flew what is slot 2's now
                              ('[0x77]', '0000000000069534')):
                with self.subTest(look=look, last=last, row=row), mock.patch.dict(milestone.os.environ, {milestone.LOOK_SWITCH: look}):
                    session, text, said = self.walks_aboard('boron', last, row)
                    self.assertEqual((session['player_ship'], session['player_macro'], session['player_sector'], session['hulls']),
                                     ('0000000000069534', 'ship_arg_s_scout_01_a_macro', 'cluster_23_sector001_macro',
                                      {'2': '000000000003ce11'}))
                    self.assertNotIn('shipless', session)
                    self.assertIn('macro="ship_bor_l_carrier_01_a_macro" owner="boron" id="[0x77]"', text)
                    self.assertTrue(any('player 1 stands aboard ship_bor_l_carrier_01_a_macro of boron: it stays theirs' in line
                                        for line in said), said)
                    self.assertTrue(any('slot 1 walks where it stood (room 0000000000000078), its ship ship_arg_s_scout_01_a_macro'
                                        in line for line in said), said)

    HULL = {'macro': 'ship_ter_s_fighter_01_a_macro', 'equipment': [], 'ammunition': {}, 'software': [], 'thrusters': [],
            'groups': [], 'units': {}, 'crew': [], 'zone': None, 'sector': 'cluster_100_sector001_macro', 'x': 100, 'y': 200,
            'z': 300, 'yaw': 45, 'seed': 1, 'pilot': False}

    def new_ship(self):
        """The start's ship as this PC's game data gives it, without a game on the PC that runs the test."""
        stack, none = contextlib.ExitStack(), {'player': {}, 'blueprints': [], 'research': []}
        catalog = mock.Mock(record=mock.Mock(return_value=none), defaults=mock.Mock(return_value=none), scripts=None)
        stack.enter_context(mock.patch.object(milestone, 'game_data_root', return_value=self.root))
        stack.enter_context(mock.patch.object(milestone, 'start_catalog', return_value=catalog))
        stack.enter_context(mock.patch.object(milestone, 'hq_plots'))
        stack.enter_context(mock.patch.object(milestone, '_replacement_hull', return_value=dict(self.HULL)))
        return stack

    def assert_player1_stands_with_a_new_ship(self, session):
        """Every name the companies' setup looks for is a ship of the save or one this session makes: it stopped every PC over
        a name of neither (gv-0293r2f-flyb-p1, 25 Dec)."""
        _, _, _, session_start = milestone.tools()
        self.assertEqual((session['player_ship'], session['player_macro'], session['player_sector']),
                         (milestone.late_hull(1), self.HULL['macro'], self.HULL['sector']))
        self.assertNotIn('shipless', session)
        self.assertEqual(session['late_slots'], [1])
        self.assertEqual(session_start.late_config_lines(session),
                         [f"X4LAN_CONFIG.native_gate_late_slots = {{[1]='{milestone.late_hull(1)}'}}"])
        md = session_start.late_hulls_md(session)   # made and parked: nobody is taken off their feet, nobody is paid
        self.assertIn('X4LAN_LateHulls.Ship1', md)
        for word in ('teleport_player', 'Seat1', 'reward_player', 'add_inventory', '<pilot'):
            self.assertNotIn(word, md)

    def test_player1_walking_aboard_an_npc_ship_with_no_ship_named_takes_another_of_theirs(self):
        session, _, said = self.walks_aboard('boron', None, None)
        self.assertEqual((session['player_ship'], session['player_macro'], session['player_sector']),
                         ('0000000000069534', 'ship_arg_s_scout_01_a_macro', 'cluster_23_sector001_macro'))
        self.assertNotIn('shipless', session)
        self.assertNotIn('late_slot1', session)
        self.assertTrue(any("slot 1's ship is another one of theirs: 0000000000069534" in line for line in said), said)

    def test_player1_walking_with_no_ship_left_gets_a_new_one_where_the_start_is(self):
        with self.new_ship():
            session, _, said = self.walks_aboard('boron', '[0x69534]', '0000000000069534', own='argon')   # sold
        self.assert_player1_stands_with_a_new_ship(session)
        self.assertTrue(any('a new ship_ter_s_fighter_01_a_macro waits in cluster_100_sector001_macro' in line for line in said), said)
        self.assertTrue(any('slot 1 walks where it stood (room 0000000000000078)' in line for line in said), said)

    def test_a_placeholder_nobody_makes_is_refused_before_anybody_loads(self):
        _, _, _, session_start = milestone.tools()
        with self.new_ship():
            session, _, _ = self.walks_aboard('boron', '[0x69534]', '0000000000069534', own='argon')
        path = self.root / 'new/session.json'
        session_start.session_of(path)
        del session['late_slots']
        path.write_text(json.dumps(session), encoding='utf-8')
        with self.assertRaisesRegex(session_start.SessionError, 'slot 1 has no ship in the save'):
            session_start.session_of(path)

    def test_no_game_data_to_make_player1_a_ship_is_said(self):
        with mock.patch.object(milestone, 'game_data_root', return_value=None), \
             self.assertRaisesRegex(SystemExit, 'has no ship left, and this PC has no game data'):
            self.walks_aboard('boron', '[0x69534]', '0000000000069534', own='argon')

    def test_the_ship_player1_gave_away_stays_with_its_new_owner(self):
        """25 Dec: player 1 stood on a station and gave the ship they flew last to player 2: the continue made it theirs again,
        and was refused for everybody when player 2 flew it. They stand where they stood, in their session's first ship if
        that is still theirs, else without one."""
        gone = milestone.late_hull(1)
        for look in ('', '0'):
            for last, flown, own in (('[0x3ce11]', '000000000003ce11', '0000000000069534'),   # player 2 sits in it by now
                                     ('[0x69534]', '000000000003ce11', gone)):               # their only one
                with self.subTest(look=look, last=last), self.new_ship(), mock.patch.dict(milestone.os.environ, {milestone.LOOK_SWITCH: look}):
                    self.setUp()
                    text = save_text(2, p1_in_ship=False, p1_last=last, slot2_owner='x4lan_player2')
                    if own == gone:
                        text = text.replace('macro="ship_arg_s_scout_01_a_macro" owner="player"',
                                            'macro="ship_arg_s_scout_01_a_macro" owner="x4lan_player2"')
                    row = last[1:-1][2:].rjust(16, '0')
                    rows = {'1': {'player': '0000000000069539', 'ship': row, 'walking': True, 'inventory': None, 'research': []},
                            '2': {'player': '0000000000160455', 'ship': flown, 'walking': False, 'inventory': [], 'research': []}}
                    first, said = dict(FIRST, mode='factions', player_ship='0000000000069534'), []
                    self.prepare(self.milestone(text, slots=rows, session=first, recipe=dict(RECIPE, mode='factions')), log=said.append)
                    session = json.loads((self.root / 'new/session.json').read_text())
                    self.assertEqual((session['player_ship'], session['hulls']), (own, {'2': flown}), said)
                    if own == gone:
                        self.assert_player1_stands_with_a_new_ship(session)
                    self.assertTrue(any("is x4lan_player2's now: it stays theirs" in line for line in said), said)
                    self.assertTrue(any('slot 1 walks where it stood (room 0000000000000078)' in line for line in said), said)

    def test_player1_aboard_a_ship_of_the_players_continues_in_it(self):
        session, _, said = self.walks_aboard('player', '[0x69534]')   # walking in its own capital ship: that ship, as before
        self.assertEqual((session['player_ship'], session['player_macro']), ('0000000000000077', 'ship_bor_l_carrier_01_a_macro'))
        self.assertFalse(any('it stays theirs' in line for line in said), said)

    def test_player1_walking_on_a_dock_pad_continues(self):
        """The owner's save of 10 Dec after a view bug: X4's player walking (first person) on a station's M dock pad, under
        the dockingbay's player connection, its ship out in space. The session starts with it where it stood; without a
        lastcontrolled ship the sidecar's slot 1 ship is slot 1's."""
        for last in ('[0x69534]', None):
            said = []
            self.setUp()
            self.prepare(self.milestone(save_text(2, p1_in_ship=False, p1_last=last,
                                                  p1_place=('dockingbay', 'dockingbay_arg_m_01_hightech_macro'))), log=said.append)
            session = json.loads((self.root / 'new/session.json').read_text())
            self.assertEqual((session['player_ship'], session['player_macro']), ('0000000000069534', 'ship_arg_s_scout_01_a_macro'))
            self.assertTrue(any('slot 1 walks where it stood (dockingbay 0000000000000078 (dockingbay_arg_m_01_hightech_macro))'
                                in line for line in said), said)
            with gzip.open(self.root / 'new' / milestone.SESSION_SAVE, 'rt', encoding='utf-8') as f:
                self.assertIn('<component class="dockingbay" macro="dockingbay_arg_m_01_hightech_macro" connection="space" id="[0x78]">'
                              '\n<connections>\n<connection connection="room">\n<component class="player"', f.read())   # not moved

    def test_what_cannot_continue_is_refused(self):
        with self.assertRaisesRegex(SystemExit, 'has no ship there'):
            self.prepare(self.milestone(save_text(2, p1_in_ship=False)))
        self.setUp()
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):   # no game data for a new ship
            with self.assertRaisesRegex(SystemExit, 'belongs to argon'):
                self.prepare(self.milestone(save_text(2, slot2_owner='argon')))
        self.setUp()
        path = self.milestone()
        with gzip.open(path, 'ab') as f:
            f.write(b'<!-- changed -->\n')
        with self.assertRaisesRegex(SystemExit, 'SHA-256 differs'):
            self.prepare(path)
        self.setUp()
        path = self.milestone()
        (self.root / f'milestones/{NAME}.json').unlink()
        with self.assertRaisesRegex(SystemExit, 'no sidecar'):
            self.prepare(path)
        self.setUp()   # a save of a session with open slots continues (tests/test_launcher_add_player.py: a slot never joined)
        result, calls = self.prepare(self.milestone(recipe=dict(RECIPE, open=[2])))
        self.assertEqual(result['outcome'], 'ready')
        self.assertNotIn('--open', calls[0])            # every slot loads together; slot 2 had joined (its row names its player)
        never = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                 '2': {'player': None, 'ship': '000000000003ce11', 'walking': False, 'inventory': None, 'research': []}}
        self.setUp()   # ...and one whose open slot 2 never joined, continued by 2: its ship kept, its story begun in this session (fresh)
        result, _ = self.prepare(self.milestone(recipe=dict(RECIPE, open=[2]), slots=never), players=2)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['continue']['fresh'], session['hulls']['2']), ('ready', [2], '000000000003ce11'))
        self.setUp()   # ...by the players who played (no --players, 10 Dec): slot 2 is left out, a game of player 1
        result, calls = self.prepare(self.milestone(recipe=dict(RECIPE, open=[2]), slots=never))
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['players'], session['hulls']), ('ready', 1, {}))
        self.assertEqual(calls[0][calls[0].index('--players') + 1], '1')
        self.setUp()   # another player's ship, and no game data for a new one
        named = {'2': {'player': None, 'ship': '0000000000069534', 'walking': False, 'inventory': [], 'research': []}}
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            with self.assertRaisesRegex(SystemExit, 'another slot'):
                self.prepare(self.milestone(save_text(1), slots=named))
        self.setUp()   # its saved player sits in its own: that one
        self.prepare(self.milestone(slots=named))
        self.assertEqual(json.loads((self.root / 'new/session.json').read_text())['hulls']['2'], '000000000003ce11')

    WRECK = ('owner="{0}" id="[0x3ce11]"', 'state="wreck" owner="{0}" id="[0x3ce11]"')

    def wrecked(self, text, owner='player'):
        """The save with slot 2's ship destroyed: X4 keeps the wreck, its ID and its owner (state="wreck")."""
        whole, wreck = (w.format(owner) for w in self.WRECK)
        self.assertEqual(text.count(whole), 1)
        return text.replace(whole, wreck)

    def with_hull(self, path, **kw):
        """prepare() with a catalogue that knows one start's ship, for a replacement hull."""
        _, _, _, session_start = milestone.tools()

        class FakeCatalog:
            def record(self, sid):
                return {'player': {'blueprints': [], 'research': []}}

            def defaults(self, sid):
                return {'blueprints': [], 'research': []}

        tpl = {'ship': {'macro': 'ship_ter_s_fighter_01_a_macro', 'equipment': [], 'ammunition': {}, 'software': [],
                        'thrusters': [], 'groups': [], 'units': {}, 'crew': []},
               'place': {'sector': 'cluster_100_sector001_macro', 'zone': 'zone_001_cluster_100_sector001_macro',
                         'x': 100.0, 'y': 200.0, 'z': 300.0, 'yaw': 45.0, 'near': True}, 'class': 'b'}
        logs = []
        with mock.patch.object(session_start.gamestarts, 'galaxy_of', return_value='xu_ep2_universe_macro'), \
             mock.patch.object(session_start.gamestarts, 'template', return_value=tpl), \
             mock.patch.object(session_start.gamestarts, 'per_player_refusal', return_value=None), \
             mock.patch.object(session_start, 'hq_plot', return_value=None):
            result, _ = self.prepare(path, log=logs.append, catalog=FakeCatalog(), **kw)
        return result, json.loads((self.root / 'new/session.json').read_text()), logs

    def test_a_ship_destroyed_before_the_save_is_nobodys_seat(self):
        """25 Dec: player 2's parked ship was shot while player 2 still loaded; a resync or a continue then named the wreck as
        its ship and every PC would have stopped at its take. It gets its start's ship again; its story still begins there."""
        never = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                 '2': {'player': None, 'ship': '000000000003ce11', 'walking': False, 'inventory': None, 'research': []}}
        spare = ('<component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x4bb20]">\n<offset/>\n'
                 '</component>\n')
        text = self.wrecked(save_text(2)).replace('<connection connection="ships">\n', '<connection connection="ships">\n' + spare, 1)
        result, session, logs = self.with_hull(self.milestone(text, recipe=dict(RECIPE, open=[2]), slots=never), players=2)
        self.assertEqual(result['outcome'], 'ready')
        self.assertEqual((session['hulls']['2'], session['late_slots'], session['continue']['fresh']), (milestone.late_hull(2), [2], [2]))
        self.assertEqual((session['slots']['2']['ship'], session['slots']['2']['kit']),
                         ('ship_ter_s_fighter_01_a_macro', FIRST['slots']['2'].get('kit')))   # not the company's spare; its start's kit
        self.assertTrue(any('was destroyed (never joined); spawning replacement' in line for line in logs), logs)
        self.assertTrue(any('its ship is new and its story begins' in line for line in logs), logs)
        self.setUp()   # shot in the save's own step with its player in it: a new ship as after a death, what they carried kept
        result, session, logs = self.with_hull(self.milestone(self.wrecked(save_text(2))))
        self.assertEqual((result['outcome'], session['hulls']['2'], session['late_slots']), ('ready', milestone.late_hull(2), [2]))
        self.assertNotIn('fresh', session['continue'])
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 4}])
        self.assertTrue(any('was destroyed (in it at the save); spawning replacement' in line for line in logs), logs)
        self.setUp()   # the same at one of its turrets: the lost ship's post is none of the new one's
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': [],
                      'post': 'gunnercontrol'}}
        result, session, logs = self.with_hull(self.milestone(self.wrecked(save_text(2)), slots=rows))
        self.assertEqual((result['outcome'], session['late_slots']), ('ready', [2]))
        self.assertNotIn('post', session['continue']['slots']['2'])
        self.setUp()   # no game data for a new ship: said, not begun with a wreck
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            with self.assertRaisesRegex(SystemExit, 'was destroyed before the save'):
                self.prepare(self.milestone(self.wrecked(save_text(2)), recipe=dict(RECIPE, open=[2]), slots=never), players=2)

    @staticmethod
    def owned(ship, owner, pilot=None, macro='ship_arg_s_fighter_01_a_macro', state='', cockpit=True):
        """A ship of OWNER beside the others, in X4's line shape; pilot: who holds its helm ('aipilot', 'playerpilot')."""
        return (f'<component class="ship_s" macro="{macro}" {state}owner="{owner}" id="[{ship}]">\n<offset/>\n'
                + (f'<control>\n<post id="defence" component="[0x9]"/>\n<post id="{pilot}" component="[0x9]"/>\n</control>\n' if pilot else '')
                + ('<connections>\n<connection connection="con_cockpit">\n<component class="cockpit" macro="cockpit_x_macro" connection="ship"/>\n'
                   '</connection>\n</connections>\n' if cockpit else '') + '</component>\n')

    def test_who_sat_in_a_ship_that_was_sold_begins_in_another_of_their_own(self):
        """main, 25 Dec: a player who sat in a ship that is sold or given away gets another ship of their own first, a new one only
        when they have none; who lost it by a shot gets a new one. Nobody is put into a working ship of a company all share."""
        at = '<connection connection="ships">\n'
        ours, taken = 'x4lan_player2', 'terran'
        work, free, late = self.owned('0x4aa10', '{0}', 'aipilot'), self.owned('0x4bb20', '{0}'), milestone.late_hull(2)
        no_ship = [self.owned('0x4aa11', '{0}', state='state="wreck" '), self.owned('0x4aa12', '{0}', state='state="construction" '),
                   self.owned('0x4aa13', '{0}', macro='ship_gen_s_lasertower_01_a_macro'), self.owned('0x4aa14', '{0}', cockpit=False),
                   self.owned('0x4aa15', 'x4lan_player3'), self.owned('0x4aa16', 'argon')]
        cases = [('factions', taken, work + free, '000000000004bb20'), ('factions', 'x4lan_player3', free, '000000000004bb20'),
                 ('factions', taken, work, '000000000004aa10'), ('factions', taken, ''.join(no_ship), late), ('factions', taken, '', late),
                 ('coop', taken, work + free, '000000000004bb20'), ('coop', taken, work, late), ('factions', 'wreck', work + free, late)]
        for mode, owner, spare, ship in cases:
            with self.subTest(mode=mode, owner=owner, spare=spare.count('class="ship_'), ship=ship):
                self.setUp()
                own = ours if mode == 'factions' else 'player'
                text = self.wrecked(save_text(2, slot2_owner=own), own) if owner == 'wreck' else save_text(2, slot2_owner=owner)
                text = text.replace(at, at + spare.replace('{0}', own), 1)
                first = {**json.loads(json.dumps(FIRST)), 'mode': mode}
                result, session, logs = self.with_hull(self.milestone(text, session=first, recipe=dict(RECIPE, mode=mode)))
                self.assertEqual((result['outcome'], session['hulls']['2']), ('ready', ship))
                self.assertEqual(session.get('late_slots'), [2] if ship == late else None)
                block = session['continue']['slots']['2']
                self.assertEqual(block['inventory'], [{'ware': 'weapon_x', 'amount': 4}])
                self.assertFalse({'foot', 'put_back', 'suit', 'throttle', 'post'} & set(block))   # at its helm, at rest
                if ship != late:
                    self.assertEqual(session['slots']['2']['ship'], 'ship_arg_s_fighter_01_a_macro')
                    self.assertTrue(any(f'belongs to {owner} (in it at save); continuing with owned ship {ship}' in line for line in logs), logs)

    def test_another_ship_is_one_nobody_flies_then_one_near_then_the_first(self):
        ship = lambda helm=False, sector='a', cockpit=True: {'helm': helm, 'sector': sector, 'cockpit': cockpit}
        pick = milestone._another_ship
        self.assertEqual(pick({'1': ship(True), '3': ship(), '2': ship(sector='b')}, 'a'), '3')
        self.assertEqual(pick({'2': ship(), '1': ship()}, 'a'), '1')
        self.assertEqual(pick({'1': ship(True, 'b'), '2': ship(True)}, 'a'), '2')
        self.assertEqual(pick({'1': ship(cockpit=False), '2': ship(True)}, 'a', seat=True), '2')
        self.assertIsNone(pick({'2': ship(True)}, 'a', seat=True, shared=True))
        self.assertEqual(pick({'2': ship(True)}, 'a', shared=True), '2')   # they stand on foot: it is theirs by name only
        self.assertIsNone(pick({}))

    def test_a_ship_taken_over_under_its_seated_player_costs_a_ship_not_the_game(self):
        """25 Dec, a test game: player 2 sat in their ship when it went over to argon (X4 can do that by boarding); the Resync's
        save was refused by the host's own launcher, and the other player waited for a game that never opened."""
        result, session, logs = self.with_hull(self.milestone(save_text(2, slot2_owner='argon')))
        self.assertEqual((result['outcome'], session['hulls']['2'], session['late_slots']), ('ready', milestone.late_hull(2), [2]))
        self.assertNotIn('fresh', session['continue'])
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 4}])
        self.assertTrue(any('belongs to argon (in it at the save); spawning replacement' in line for line in logs), logs)
        self.setUp()   # another player's company took it, and player 2 still sits in it
        result, session, logs = self.with_hull(self.milestone(save_text(2, slot2_owner='x4lan_player3')))
        self.assertEqual((result['outcome'], session['hulls']['2'], session['late_slots']), ('ready', milestone.late_hull(2), [2]))
        self.assertTrue(any('belongs to x4lan_player3 (in it at the save); spawning replacement' in line for line in logs), logs)

    def test_no_way_a_slots_ship_can_go_refuses_the_save(self):
        """25 Dec (main: 'a save may be refused only when X4 itself could not load it'): every other way to a save of which the
        launcher said that slot 2 has no ship. A new one at whose helm it begins, what it carried kept; said in the log."""
        one = {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []}
        away = {'player': None, 'ship': '000000000003ce11', 'walking': False, 'inventory': None, 'research': []}
        there = {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'research': []}
        open2 = dict(RECIPE, open=[2])
        cases = [('parked, boarded, its player away', save_text(1, slot2_owner='argon'),
                  away, RECIPE, 'belongs to argon (its player was away)'),
                 ('parked, boarded, never joined', save_text(1, slot2_owner='argon'), away, open2, 'belongs to argon (never joined)'),
                 ('its faction is gone', save_text(2, slot2_owner='ownerless'), there, RECIPE, 'belongs to ownerless (in it at the save)'),
                 ('player 1 flies it now', save_text(1), dict(away, ship='0000000000069534'), RECIPE,
                  'is flown by another player (its player was away)'),
                 ('no row and no player object', save_text(1), None, RECIPE, 'had no ship at save (its player was away)')]
        for name, text, row, recipe, said in cases:
            with self.subTest(name):
                self.setUp()
                slots = {'1': one, **({'2': row} if row else {})}
                result, session, logs = self.with_hull(self.milestone(text, slots=slots, recipe=recipe), players=2)
                self.assertEqual((result['outcome'], session['hulls']['2'], session['late_slots']), ('ready', milestone.late_hull(2), [2]))
                self.assertTrue(any(said in line and 'spawning replacement' in line for line in logs), logs)

    def test_a_ship_another_player_flies_stays_with_them(self):
        """In one company any player may take any ship: player 2 on foot, and player 1 flies the ship player 2 left ('another
        slot's too' for everybody until 25 Dec). Player 1 keeps it, player 2 gets another one of the company's."""
        logs = []
        result, _ = self.prepare(self.walking_sold_save('player', mode='coop', slot2_row_ship='0000000000069534'), log=logs.append)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['player_ship'], session['hulls']['2']), ('ready', '0000000000069534', '000000000003ce11'))
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertTrue(any('is flown by another player (on foot at save); continuing with owned ship 000000000003ce11' in line
                            for line in logs), logs)

    def riding(self, own, room):
        """The save with player 1 a guest aboard the ship player 2 flies, in a room of it or in its cockpit."""
        text = save_text(2, p1_in_ship=False, p1_last='[0x69534]', slot2_owner=own)
        a = text.index('<component class="player" macro="character_player_discover_macro" connection="room" name=')
        b = text.index('</component>', a) + len('</component>\n')
        guest, text = text[a:b], text[:a] + text[b:]
        if room:
            guest = ('<component class="room" macro="room_ter_corridor_01_macro" connection="space" id="[0x7a]">\n<connections>\n'
                     '<connection connection="room">\n' + guest + '</connection>\n</connections>\n</component>\n')
        at = text.rindex('<component class="player"', 0, text.index('id="[0x160455]"'))
        return text[:at] + guest + text[at:]

    def off_the_tree(self, text, player='0x160455'):
        """The save without that player object: the gate has taken it off X4's tree, as it does with all of the slots 2..N
        while anybody is on foot; what names it stays."""
        a = text.rindex('<component class="player"', 0, text.index(f'id="[{player}]"'))
        lines, depth, end = text[a:].splitlines(keepends=True), 0, a
        for line in lines:
            depth += line.lstrip().startswith('<component') and not line.rstrip().endswith('/>')
            depth -= line.strip() == '</component>'
            end += len(line)
            if not depth:
                break
        return text[:a] + text[end:]

    def test_a_test_refuses_the_saves_it_names(self):
        save = self.milestone(save_text(2))
        with mock.patch.dict(os.environ, {'X4LS_TEST_REFUSE_SAVE': Path(save).name[:6]}), self.assertRaisesRegex(SystemExit, 'refused by a test'):
            self.prepare(save)
        with mock.patch.dict(os.environ, {'X4LS_TEST_REFUSE_SAVE': 'no such name'}):
            self.assertEqual(self.prepare(save)[0]['outcome'], 'ready')

    def test_who_sits_at_the_helm_keeps_the_ship_and_a_guest_is_a_guest(self):
        """25 Dec: the host stood (or sat) aboard the ship another player flies when somebody pressed Resync, or the ship the host
        flew last was flown by that player now: 'another slot's too', and nobody came back. Nobody loses a ship by it."""
        one = lambda ship, walking: {'player': '0000000000069539', 'ship': ship, 'walking': walking, 'inventory': None, 'research': []}
        two = {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': []}
        moves = '<movement forceposition="0" player="1" class="player">'
        for mode, own in (('coop', 'player'), ('factions', 'x4lan_player2')):
            first = {**json.loads(json.dumps(FIRST)), 'mode': mode}
            outside = save_text(2, p1_in_ship=False, p1_last='[0x3ce11]', slot2_owner=own)
            cases = [('on a station, its last ship flown by player 2', outside, ship, True, '0000000000000078') for ship in ('000000000003ce11', '0000000000069534')]
            cases += [(f'aboard, room {room}, walking {walking}', self.riding(own, room), '0000000000069534', walking, '000000000000007a' if room else None)
                      for room in (True, False) for walking in (True, False)]
            # The same with nobody's object of the slots 2..N in the save, as X4 writes it while the guest stands (gr-0294b-c-p1)
            cases += [(name + ', the pilot off the tree', self.off_the_tree(text), *rest) for name, text, *rest in cases]
            for name, text, ship, walking, room in cases:
                with self.subTest(mode=mode, case=name):
                    self.setUp()
                    logs = []
                    result, _ = self.prepare(self.milestone(text, slots={'1': one(ship, walking), '2': two}, session=first,
                                                            recipe=dict(RECIPE, mode=mode)), log=logs.append)
                    session = json.loads((self.root / 'new/session.json').read_text())
                    self.assertEqual((result['outcome'], session['player_ship'], session['hulls'], session.get('late_slots')),
                                     ('ready', '0000000000069534', {'2': '000000000003ce11'}, None))
                    self.assertTrue(any(('player 2 flies ship_ter_s_fighter_01_a_macro' in line or "x4lan_player2's now" in line)
                                        and 'it stays theirs' in line for line in logs), logs)
                    self.assertTrue(any(f'slot 1 walks where it stood (room {room}' in line for line in logs), logs)
                    with gzip.open(self.root / 'new' / milestone.SESSION_SAVE, 'rt', encoding='utf-8') as f:
                        copy = f.read()
                    fighter = copy[copy.index('id="[0x3ce11]"'):]
                    self.assertNotIn(moves, fighter[:fighter.index('<connections>')])   # player 2's: no controller of X4's player for it
        self.setUp()   # player 2 has no row, and player 1's names the ship: player 1 flies it, player 2 gets another
        result, session, _ = self.with_hull(self.milestone(self.riding('player', False), slots={'1': one('000000000003ce11', False)}))
        self.assertEqual((result['outcome'], session['player_ship'], session['hulls']['2']), ('ready', '000000000003ce11', milestone.late_hull(2)))

    def test_a_guest_in_a_parked_ship_does_not_get_it(self):
        """26 Dec, a test game: the host stood in player 2's docked ship and player 2 beside it on the dock when Resync was pressed:
        the ship was the host's behind it, and player 2 had the host's own, 190 km away. Refused up to 0.29.3.1."""
        row = lambda player, ship, walking=True: {'player': player, 'ship': ship, 'walking': walking, 'inventory': [], 'research': []}
        two = row('0000000000160455', '000000000003ce11')
        moves = '<movement forceposition="0" player="1" class="player">'
        for own, room, tree, walking in ((o, r, t, w) for o in ('player', 'x4lan_player2') for r in (True, False) for t in (True, False)
                                         for w in (True, False)):   # (on foot, or in a guest's seat)
            mode = 'coop' if own == 'player' else 'factions'
            text = self.riding(own, room) if tree else self.off_the_tree(self.riding(own, room))   # player 2's object in the save or not
            with self.subTest(mode=mode, room=room, tree=tree, walking=walking):
                self.setUp()
                logs = []
                save = self.milestone(text, slots={'1': row('0000000000069539', '0000000000069534', walking), '2': two},
                                      session={**json.loads(json.dumps(FIRST)), 'mode': mode}, recipe=dict(RECIPE, mode=mode))
                result, _ = self.prepare(save, log=logs.append)
                session = json.loads((self.root / 'new/session.json').read_text())
                self.assertEqual((result['outcome'], session['player_ship'], session['hulls'], session.get('late_slots')),
                                 ('ready', '0000000000069534', {'2': '000000000003ce11'}, None), logs)
                self.assertTrue(any(('player 2 left ship_ter_s_fighter_01_a_macro, player 1 is a guest aboard' in line or "x4lan_player2's now" in line)
                                    and 'it stays theirs' in line for line in logs), logs)
                self.assertFalse(any('flown by another player' in line for line in logs), logs)
                with gzip.open(self.root / 'new' / milestone.SESSION_SAVE, 'rt', encoding='utf-8') as f:
                    copy = f.read()
                fighter = copy[copy.index('id="[0x3ce11]"'):]
                self.assertNotIn(moves, fighter[:fighter.index('<connections>')])
        for own in ('player', 'x4lan_player2'):   # player 1 has no ship at all: one of their company's or a new one, never the friend's
            with self.subTest('no ship of their own', own=own):
                self.setUp()
                mode = 'coop' if own == 'player' else 'factions'
                text = self.off_the_tree(self.riding(own, True))
                save = self.milestone(text, slots={'1': row('0000000000069539', None), '2': two},
                                      session={**json.loads(json.dumps(FIRST)), 'mode': mode}, recipe=dict(RECIPE, mode=mode))
                result, session, _ = self.with_hull(save)
                self.assertEqual((result['outcome'], session['hulls']['2']), ('ready', '000000000003ce11'))
                self.assertNotEqual(session['player_ship'], '000000000003ce11')
        self.setUp()   # player 1 flew it last themselves (their row names it too): theirs, player 2 gets another
        save = self.milestone(self.off_the_tree(self.riding('player', True)), slots={'1': row('0000000000069539', '000000000003ce11'), '2': two})
        result, session, _ = self.with_hull(save)
        self.assertEqual((result['outcome'], session['player_ship']), ('ready', '000000000003ce11'))
        self.assertNotEqual(session['hulls']['2'], '000000000003ce11')

    def test_a_wreck_is_no_way_home_for_a_player_in_the_suit(self):
        ship = lambda **more: {'class': 'ship_m', 'owner': 'x4lan_player2', **more}
        first, left = {'hulls': {'2': '[0x2]'}}, (None, '[0x1]')
        home = lambda components, taken=(): milestone.suit_home(2, left, first, components, set(taken), 'x4lan_player2')
        self.assertEqual(home({'[0x1]': ship(), '[0x2]': ship()}), '[0x1]')
        self.assertEqual(home({'[0x1]': ship(wreck=True), '[0x2]': ship()}), '[0x2]')
        self.assertIsNone(home({'[0x1]': ship(wreck=True), '[0x2]': ship(owner='player')}))    # the other one was given away
        self.assertIsNone(home({'[0x1]': ship(wreck=True), '[0x2]': ship()}, ['[0x2]']))
        left = ('[0x3]', '[0x1]')   # the game's own word first, what the player object last controlled behind it
        self.assertEqual(home({'[0x1]': ship(), '[0x2]': ship(), '[0x3]': ship()}), '[0x3]')
        self.assertEqual(home({'[0x1]': ship(), '[0x2]': ship(), '[0x3]': ship(wreck=True)}), '[0x1]')

    def test_a_player_killed_in_the_suit_has_no_ship_in_the_save(self):
        """25 Dec: from a death in the spacesuit to the new ship (300 steps and 15) the save's row names the suit, which is gone:
        the resync and every continue of that save were refused ('is not a ship of the save'). A new ship, what they carried kept."""
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '00000000000abcde', 'walking': False, 'inventory': [{'ware': 'weapon_x', 'amount': 3}],
                      'research': []}}
        for ship, said in (('00000000000abcde', 'saved ship 00000000000abcde is no longer in the save (its player had just died); spawning'),
                           (None, 'had no ship at save (its player had just died); spawning')):
            self.setUp()
            rows['2']['ship'] = ship
            result, session, logs = self.with_hull(self.milestone(save_text(1), slots=rows))
            self.assertEqual((result['outcome'], session['hulls']['2'], session['late_slots']), ('ready', milestone.late_hull(2), [2]))
            self.assertNotIn('fresh', session['continue'])
            self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 3}])
            self.assertTrue(any(said in line for line in logs), logs)
            self.setUp()   # no game data for a new ship: said
            with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
                with self.assertRaisesRegex(SystemExit, 'is not a ship of the save' if ship else 'its player had just died and no replacement'):
                    self.prepare(self.milestone(save_text(1), slots=rows))
        self.setUp()   # the row names a ship that is gone, but its player sits in one of the save: the save says who sits where
        rows['2']['ship'] = '00000000000abcde'
        result, session, logs = self.with_hull(self.milestone(save_text(2), slots=rows))
        self.assertEqual((result['outcome'], session['hulls']['2'], session.get('late_slots')), ('ready', '000000000003ce11', None))
        self.assertTrue(any('slot 2: its row names ship 00000000000abcde, its saved player sits in another' in line for line in logs), logs)
        self.setUp()   # its slot open for a hot join, and joined: no new player, and not left out
        result, session, _ = self.with_hull(self.milestone(save_text(1), recipe=dict(RECIPE, open=[2]), slots=rows))
        self.assertEqual((result['outcome'], session['players'], session['late_slots']), ('ready', 2, [2]))
        self.assertNotIn('fresh', session['continue'])
        self.setUp()   # never joined, and nothing is left of its parked ship: its start's ship and kit
        rows['2'] = {'player': None, 'ship': '00000000000abcde', 'walking': False, 'inventory': None, 'research': []}
        result, session, _ = self.with_hull(self.milestone(save_text(1), recipe=dict(RECIPE, open=[2]), slots=rows), players=2)
        self.assertEqual((result['outcome'], session['late_slots'], session['continue']['fresh']), ('ready', [2], [2]))
        self.assertEqual(session['slots']['2']['kit'], FIRST['slots']['2'].get('kit'))

    def test_a_walking_slots_wreck_and_a_spare_that_is_one(self):
        """On foot with its own ship destroyed: as one that sold it. A destroyed spare is no ship to go on with either."""
        spare = ['<component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="x4lan_player2" state="wreck" id="[0x4bb20]">',
                 '<offset/>', '</component>',
                 '<component class="ship_m" macro="ship_ter_m_trans_container_01_a_macro" owner="x4lan_player2" id="[0x4cc30]">',
                 '<offset/>', '</component>']
        path = self.walking_sold_save('x4lan_player2', extra_ships=spare, mode='factions')
        text = self.wrecked(gzip.decompress(path.read_bytes()).decode(), 'x4lan_player2')
        rows = json.loads((path.parent / f'{NAME}.json').read_text())
        logs = []
        self.setUp()
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, _ = self.prepare(self.milestone(text, slots=rows['slots'], session=rows['session'], recipe=rows['recipe']),
                                     log=logs.append)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['hulls']['2']), ('ready', '000000000004cc30'))
        self.assertTrue(any('was destroyed (on foot at save); continuing with owned ship 000000000004cc30' in line for line in logs), logs)

    def test_a_save_not_the_one_the_game_reported_is_refused(self):
        path = self.milestone(verified=True)
        size = path.stat().st_size
        self.setUp()
        result, _ = self.prepare(self.milestone(verified=True, bytes=size))
        self.assertEqual(result['outcome'], 'ready')
        self.setUp()   # issue #10 (16 Dec): the collector found the file other than the gate's hash and still it went on to 'ready'
        with self.assertRaisesRegex(SystemExit, 'not the one the game reported when it saved'):
            self.prepare(self.milestone(verified=False, bytes=size))
        self.assertFalse((self.root / 'new').exists())
        self.setUp()   # ...or the sidecar's length is not the file's
        with self.assertRaisesRegex(SystemExit, f'{size} bytes, the sidecar says {size + 1}'):
            self.prepare(self.milestone(verified=True, bytes=size + 1))

    def crashed_autosave(self, rewrite=None, text=None):
        """An autosave of 0.28.3 .. 0.29.0.2 whose launcher died within the 15 minutes after it: the real collector takes the file the
        game wrote and its thread writes the game's name into it, but nobody notes the file's new hash any more."""
        tick = 18192
        text = (text or save_text(2)).replace('<info>', f'<info>\n<save name="MP save {tick}" date="1798092855"/>', 1).encode()
        self.assertIn(b'MP save 18192', text)
        c = zlib.compressobj(1, zlib.DEFLATED, -15, 8)       # as X4 writes it (24 Dec: two real autosaves came out byte for byte)
        body = b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\x0a' + c.compress(text) + c.flush() + struct.pack('<II', zlib.crc32(text), len(text))
        profile, folder = self.root / 'profile', self.root / 'run/saves'
        (profile / 'mpsave').mkdir(parents=True)
        (profile / f'mpsave/s{tick}.xml.gz').write_bytes(body)
        with mock.patch.object(saves, 'RETAG_SYNC_BYTES', 0):
            keeper = saves.Collector(folder, context={'session': json.loads(json.dumps(FIRST)), 'recipe': dict(RECIPE)})
            keeper.line(1, f'NATIVE_GATE PERIODIC_SAVE saved tick={tick} file=mpsave/s{tick}.xml.gz bytes={len(body)} '
                           f'sha256={hashlib.sha256(body).hexdigest()} ms=2666 at={tick + 1}', profile)
            with mock.patch.object(keeper, 'zip_poll', lambda: None):   # ...the launcher is gone before it looks again
                keeper.poll()
                self.assertTrue(keeper.zipper.wait(30))
        path, side = folder / f'c1-t{tick}.xml.gz', folder / f'c1-t{tick}.json'
        if rewrite:
            plain = gzip.decompress(path.read_bytes())
            path.write_bytes(rewrite(plain))
        data = json.loads(side.read_text(encoding='utf-8'))
        self.assertEqual((data['sha256'], data['verified'], 'xml_sha256' in data), (hashlib.sha256(body).hexdigest(), True, False))
        self.assertNotEqual(path.read_bytes(), body)
        data['slots'] = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                         '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': []}}
        side.write_text(json.dumps(data), encoding='utf-8')
        return path, side

    @staticmethod
    def writer_of_0283(plain):   # 0.28.3 .. 0.28.6 wrote the renamed file with this, later ones with saves._parallel_gzip_write
        out = io.BytesIO()
        with gzip.GzipFile(filename='', fileobj=out, mode='wb', compresslevel=1, mtime=0) as z:
            z.write(plain)
        return out.getvalue()

    def test_an_autosave_renamed_after_its_record_continues_after_a_crash(self):
        for rewrite in (None, self.writer_of_0283):
            self.setUp()
            path, side = self.crashed_autosave(rewrite)
            before, said = (path.read_bytes(), side.read_bytes()), []
            result, _ = self.prepare(path, log=said.append)
            self.assertEqual(result['outcome'], 'ready')
            self.assertTrue(any('byte for byte' in line for line in said), said)
            self.assertEqual((path.read_bytes(), side.read_bytes()), before)          # the player's files stay as they are
            state = json.loads((self.root / 'new/continued-from.json').read_text())
            self.assertEqual(state['sha256'], json.loads(before[1])['sha256'])        # ...and the save keeps its id for a later /restart

    def test_a_renamed_autosave_that_is_not_the_games_stays_refused(self):
        def flipped(plain):                                   # one digit of the world differs, a whole gzip file, the right name inside
            self.assertIn(b'rz="0.57"', plain)
            return gzip.compress(plain.replace(b'rz="0.57"', b'rz="0.58"', 1), 1)

        def cut(plain):
            return gzip.compress(plain, 1)[:-200]

        def torn(plain):
            raw = bytearray(gzip.compress(plain, 1))
            raw[len(raw) // 2] ^= 0xFF
            return bytes(raw)

        def longer(plain):
            return gzip.compress(plain, 1) + gzip.compress(b'<!-- more -->', 1)

        def another_name(plain):
            return gzip.compress(plain.replace(b'<save name="', b'<save name="x" other="', 1), 1)
        flying = save_text(2, flying=True)
        for rewrite in (flipped, cut, torn, longer, another_name):
            self.setUp()
            path, side = self.crashed_autosave(rewrite, text=flying)
            before = (path.read_bytes(), side.read_bytes())
            with self.assertRaisesRegex(SystemExit, 'SHA-256 differs'):
                self.prepare(path)
            self.assertFalse((self.root / 'new').exists())
            self.assertEqual((path.read_bytes(), side.read_bytes()), before)
        self.setUp()   # a record that knows the renamed file's hash already: another file is no renamed one
        path, side = self.crashed_autosave()
        side.write_text(json.dumps(dict(json.loads(side.read_text()), xml_sha256='0' * 64)))
        with self.assertRaisesRegex(SystemExit, 'SHA-256 differs'):
            self.prepare(path)

    def round_two(self, fresh=False):
        """A save of a continued game whose returning player 2 was a drop-in place and did not come back (issue #9, 16 Dec):
        no player object of slot 2 in the save, its row names its ship only; the session's continue block gave it its things
        (fresh: slot 2 had never joined in the game before either)."""
        from lockstep.launcher import savedgames
        first = json.loads(json.dumps(FIRST))
        first['continue'] = {'format': 'X4LAN_CONTINUE_1', 'name': NAME, 'kind': 'milestone', 'tick': 300,
                             'slots': {'2': {'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'active': [2, 'plot']}},
                             **({'fresh': [2]} if fresh else {})}
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': None, 'ship': '000000000003ce11', 'walking': False, 'inventory': None, 'research': []}}
        path = self.milestone(save_text(1), slots=rows, session=first, recipe=dict(RECIPE, open=[2]), kind='milestone')
        listed = savedgames.entry(self.root / f'milestones/{NAME}.json')
        self.assertEqual(listed['players'], netkit.milestone_players(path))   # the list and Continue count alike
        return path, listed

    def test_a_returning_player_who_did_not_come_back_keeps_its_slot_and_things(self):
        path, listed = self.round_two()
        self.assertEqual((listed['players'], listed['left_out']), (2, []))   # before: 1 and [2], its seat gone
        result, _ = self.prepare(path)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['players'], session['hulls']), ('ready', 2, {'2': '000000000003ce11'}))
        self.assertNotIn('fresh', session['continue'])                       # before: begun again as a new player
        self.assertEqual(session['continue']['slots']['2'], {'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'active': [2, 'plot']})
        self.setUp()   # a slot that never joined in the game at all: left out at the top as before
        path, listed = self.round_two(fresh=True)
        self.assertEqual((listed['players'], listed['left_out']), (1, [2]))

    def three(self, ship2, ship3):
        """A save of three players (slot 3's fighter [0x3ce50] with its player [0x170455]) whose rows name ship2 and ship3."""
        third = ['<component class="ship_s" macro="ship_ter_s_fighter_01_a_macro" owner="player" id="[0x3ce50]">', '<offset>', '</offset>',
                 '<connections>', '<connection connection="con_cockpit">',
                 '<component class="cockpit" macro="cockpit_gen_virtual_01_macro" id="[0x3ce58]">', '<connections>', '<connection connection="player">',
                 '<component class="player" macro="character_player_discover_macro" connection="room" code="ABC-123" owner="player" id="[0x170455]">',
                 '</component>', '</connection>', '</connections>', '</component>', '</connection>', '</connections>', '</component>']
        text = save_text(2).replace('<connection connection="ships">\n', '<connection connection="ships">\n' + '\n'.join(third) + '\n', 1)
        first = json.loads(json.dumps(FIRST))
        first['players'], first['hulls']['3'] = 3, '000000000016fbe2'
        first['slots']['3'] = dict(json.loads(json.dumps(first['slots']['2'])), kit=dict(first['slots']['2']['kit'], slot=3), plots=[])
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': ship2, 'walking': False, 'inventory': [], 'research': []},
                '3': {'player': '0000000000170455', 'ship': ship3, 'walking': False, 'inventory': [], 'research': []}}
        return self.milestone(text, slots=rows, session=first, recipe=dict(RECIPE, players=3))

    def test_each_slot_continues_in_the_ship_its_saved_player_sits_in(self):
        result, _ = self.prepare(self.three('000000000003ce11', '000000000003ce50'))
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['hulls']), ('ready', {'2': '000000000003ce11', '3': '000000000003ce50'}))
        self.setUp()   # the rows' ships swapped (slot 2 named slot 3's and back): two pilots would get each other's ship and cargo.
        # The save's own world says who sits where (refused until 25 Dec)
        logs = []
        result, _ = self.prepare(self.three('000000000003ce50', '000000000003ce11'), log=logs.append)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['hulls']), ('ready', {'2': '000000000003ce11', '3': '000000000003ce50'}))
        self.assertTrue(any('slot 2: its row names ship 000000000003ce50, its saved player sits in another' in line for line in logs), logs)

    def walking_sold_save(self, slot2_owner='terran', extra_ships=(), mode='factions', ship_present=True,
                          slot2_row_ship='000000000003ce11', slot2_was_late=False):
        """A save where slot 2 stood on foot (room [0x78]) and sold its active ship [0x3ce11] to an NPC wharf
        (terran, boron; dismantled -> SAVE_SLOT ship=- so slot2_row_ship=None),
        optionally owning other ships in its company (`extra_ships`)."""
        foot_md = ['<script id="400" name="X4LAN_UiReplay">',
                   '<cue id="401" name="Avatar" state="active" time="100.5">',
                   '<vars>',
                   '<value name="$slot" type="integer" value="2"/>',
                   '<value name="$walks" type="integer" value="1"/>',
                   '<value name="$room" type="component" value="[0x78]"/>',
                   '<value name="$body" type="component" value="[0x1680f2]"/>',
                   '<value name="$polls" type="integer" value="50"/>',
                   '<value name="$yaw" type="float" value="0.25"/>',
                   '<value name="$px" type="float" value="1.5"/>',
                   '<value name="$y" type="float" value="0.5"/>',
                   '<value name="$pz" type="float" value="-2.0"/>',
                   '</vars>', '</cue>', '</script>']
        room = ['<component class="station" macro="station_ter_wharf_01_macro" owner="terran" id="[0x70]">',
                '<connections>', '<connection connection="rooms">',
                '<component class="room" macro="room_ter_corridor_01_macro" id="[0x78]"/>',
                '</connection>', '</connections>', '</component>']
        text = save_text(1, slot2_owner=slot2_owner)
        if not ship_present:
            # Remove the sold ship [0x3ce11] completely (already dismantled by the wharf)
            text = re.sub(r'<component class="ship_s"[^>]*id="\[0x3ce11\]"[^>]*>.*?</component>\n', '', text, count=1, flags=re.S)
        insert = '\n'.join(room + list(extra_ships)) + '\n'
        text = text.replace('<connection connection="ships">\n', '<connection connection="ships">\n' + insert, 1)
        text = text.replace('<md>\n', '<md>\n' + '\n'.join(foot_md) + '\n', 1)
        first = json.loads(json.dumps(FIRST))
        first['mode'] = mode
        if slot2_was_late:
            first['slots']['2']['late'] = True
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': slot2_row_ship, 'walking': True,
                      'inventory': [{'ware': 'weapon_x', 'amount': 2}], 'research': ['research_radioreceiver'],
                      'active': [1, 'plot']}}
        return self.milestone(text, slots=rows, session=first, recipe=dict(RECIPE, mode=mode))

    def test_walking_slot_with_sold_ship_recovers_with_another_owned_ship(self):
        """Tier 1: Slot 2 was on foot and sold its active ship to terran/boron while owning another
        ship of its company. Continue recovers with that owned ship and keeps slot 2 on foot in its saved room."""
        backup = ['<component class="ship_m" macro="ship_ter_m_trans_container_01_a_macro" owner="x4lan_player2" id="[0x4aa10]">',
                  '<offset/>', '</component>']
        logs = []
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, _ = self.prepare(self.walking_sold_save('terran', extra_ships=backup, mode='factions'), log=logs.append)
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], '000000000004aa10')
        self.assertEqual(session['slots']['2']['ship'], 'ship_ter_m_trans_container_01_a_macro')
        self.assertNotIn('late_slots', session)
        self.assertNotIn('late', session['continue'])
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 2}])
        self.assertEqual(session['continue']['slots']['2']['research'], ['research_radioreceiver'])
        self.assertTrue(any('belongs to terran (on foot at save); continuing with owned ship 000000000004aa10' in line for line in logs), logs)

        # Coop mode: recovers with a spare `player`-owned ship (never slot 1's ship), even if the sold ship was dismantled
        self.setUp()
        coop_backup = ['<component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x4bb20]">',
                       '<offset/>', '</component>']
        logs = []
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, _ = self.prepare(self.walking_sold_save('boron', extra_ships=coop_backup, mode='coop', ship_present=False),
                                     log=logs.append)
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], '000000000004bb20')
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertTrue(any('is no longer in the save (on foot at save); continuing with owned ship 000000000004bb20' in line for line in logs), logs)

    def test_walking_slot_with_sold_ship_and_no_other_ships_spawns_late_replacement_hull(self):
        """Tier 2: Slot 2 sold its ONLY ship to boron/terran while on foot and owns zero pilotable
        ships in the save. Continue spawns a deterministic replacement hull via X4LAN_LateHulls (top-level late_slots,
        NOT continue.late) while preserving slot 2's saved inventory, research, foot room, and story ownership."""
        _, milestones_mod, _, session_start = milestone.tools()
        import native_gate_players as players_mod

        class FakeCatalog:
            def record(self, sid):
                return {'player': {'blueprints': [], 'research': []}}

            def defaults(self, sid):
                return {'blueprints': [], 'research': []}

        fake_tpl = {
            'ship': {'macro': 'ship_ter_s_fighter_01_a_macro', 'equipment': [], 'ammunition': {}, 'software': [],
                     'thrusters': [], 'groups': [], 'units': {}, 'crew': []},
            'place': {'sector': 'cluster_100_sector001_macro', 'zone': 'zone_001_cluster_100_sector001_macro',
                      'x': 100.0, 'y': 200.0, 'z': 300.0, 'yaw': 45.0, 'near': True},
            'class': 'b',
        }
        logs = []
        with mock.patch.object(session_start.gamestarts, 'galaxy_of', return_value='xu_ep2_universe_macro'), \
             mock.patch.object(session_start.gamestarts, 'template', return_value=fake_tpl), \
             mock.patch.object(session_start.gamestarts, 'per_player_refusal', return_value=None), \
             mock.patch.object(session_start, 'hq_plot', return_value=None):
            result, _ = self.prepare(self.walking_sold_save('boron', extra_ships=(), mode='factions'),
                                     log=logs.append, catalog=FakeCatalog())
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], milestone.late_hull(2))
        self.assertEqual(session['late_slots'], [2])
        self.assertNotIn('late', session['continue'])
        self.assertTrue(session['slots']['2']['late'])
        self.assertIsNone(session['slots']['2']['kit'])
        self.assertEqual(session['slots']['2']['ship'], 'ship_ter_s_fighter_01_a_macro')
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 2}])
        self.assertTrue(any('belongs to boron (on foot at save, no other owned ships); spawning replacement' in line for line in logs), logs)
        # Overlay builders: X4LAN_LateHulls spawns slot 2's hull, while slot 2's existing stories do NOT restart and keep ownership
        self.assertEqual(session_start.late_slot_numbers(session), [2])
        self.assertEqual(session_start.late_config_lines(session),
                         [f"X4LAN_CONFIG.native_gate_late_slots = {{[2]='{milestone.late_hull(2)}'}}"])
        self.assertIsNotNone(session_start.late_hulls_md(session))
        with mock.patch.object(session_start.plot_copies, 'slot_plots', return_value={2: session['slots']['2']['plots']}):
            story_lines, _, _, _ = players_mod.story_config(session)
        self.assertEqual([l for l in story_lines if 'native_gate_story' in l], [])
        self.assertTrue(any('GS_Terran1_P2' in l for l in milestones_mod.owned_lines(session)))

    def test_factions_walking_slot_never_steals_player1_ship_or_other_players_ship(self):
        """In factions mode, slot 2 must never recover with a ship owned by `player` (slot 1's company) or another
        slot's pool faction (`x4lan_player3`)."""
        p1_spare = ['<component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x4cc30]">',
                    '<offset/>', '</component>']
        # No x4lan_player2 ships and no catalog -> cannot steal slot 1's spare `player` ship
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            with self.assertRaisesRegex(SystemExit, 'belongs to terran'):
                self.prepare(self.walking_sold_save('terran', extra_ships=p1_spare, mode='factions'))

    def test_a_load_gives_no_ship_of_a_player_to_another_one(self):
        """26 Dec, the one rule: a ship that is player k's in the save stays theirs, whoever stands or sits in it, their own player at
        its helm, on the dock beside it, out in the spacesuit or not in the game; who has none of their own gets one."""
        host, friend, third = '0000000000069539', '0000000000160455', '0000000000160999'
        ship, own, suit = '000000000003ce11', '0000000000069534', '00000000001968fd'
        row = lambda player, of, walking: {'player': player, 'ship': of, 'walking': walking, 'inventory': [], 'research': []}

        def suited(company, room):   # player 2 out in the suit beside their ship, player 1 in it
            text = save_text(2, p1_in_ship=False, p1_last='[0x69534]', slot2_owner=company, slot2_suit=True)
            guest = self.riding(company, room)
            start = guest.index('<component class="room"' if room else '<component class="player"', guest.index('id="[0x3ce18]"'))
            guest = guest[start:guest.rindex('<component class="player"', 0, guest.index('id="[0x160455]"'))]
            a = text.index('<component class="player" macro="character_player_discover_macro" connection="room" name=')
            text = text[:a] + text[text.index('</component>', a) + len('</component>\n'):]
            at = text.index('<connection connection="player">\n', text.index('id="[0x3ce18]"')) + len('<connection connection="player">\n')
            return text[:at] + guest + text[at:]
        friends = {'at its helm': (row(friend, ship, False), self.riding), 'on the dock': (row(friend, ship, True), self.riding),
                   'out in the suit': (row(friend, suit, False), suited), 'not in the game': (row(None, ship, False), self.riding),
                   'out in the suit, not their start ship': (row(friend, suit, False), suited)}
        for (where, (two, text_of)), company, room, walking, has, tree in itertools.product(
                friends.items(), ('player', 'x4lan_player2'), (True, False), (True, False), (True, False), (True, False)):
            if tree and where == 'not in the game':
                continue
            mode = 'coop' if company == 'player' else 'factions'
            with self.subTest(friend=where, mode=mode, room=room, walking=walking, has=has, tree=tree):
                self.setUp()
                text = text_of(company, room) if tree else self.off_the_tree(text_of(company, room))
                if not has:   # player 1's own ship is a wreck
                    text = text.replace('owner="player" id="[0x69534]"', 'owner="player" state="wreck" id="[0x69534]"')
                first = {**json.loads(json.dumps(FIRST)), 'mode': mode}
                if where == 'out in the suit':
                    first['hulls'] = {'2': ship}
                save = self.milestone(text, slots={'1': row(host, own if has else None, walking), '2': two}, session=first,
                                      recipe=dict(RECIPE, mode=mode))
                result, session, _ = self.with_hull(save)
                two_has = session['continue']['slots']['2'].get('suit') or session['hulls']['2']
                if not tree and 'not their start ship' in where:   # nothing in the save says which ship the suit left: no way home
                    self.assertEqual(two_has, suit)
                else:
                    self.assertEqual((result['outcome'], two_has), ('ready', ship))
                self.assertEqual(session['player_ship'], own if has else milestone.late_hull(1))
                self.assertEqual(session.get('late_slots'), None if has else [1])
        for room, walking, flew in itertools.product((True, False), (True, False), ('000000000000abcd', None)):
            with self.subTest('a ship of their company that no row names', room=room, walking=walking, flew=flew):
                self.setUp()
                save = self.milestone(self.off_the_tree(self.riding('x4lan_player2', room)), slots={'1': row(host, own, walking), '2': row(friend, flew, True)},
                                      session={**json.loads(json.dumps(FIRST)), 'mode': 'factions'}, recipe=dict(RECIPE, mode='factions'))
                result, session, _ = self.with_hull(save)
                self.assertEqual((result['outcome'], session['player_ship'], session['hulls']), ('ready', own, {'2': ship}))
        with self.subTest('player 1 on a station'):   # X4 says player 1 flew it last, their row another: player 2, in the suit, left it
            self.setUp()
            text = self.off_the_tree(save_text(2, p1_in_ship=False, p1_last='[0x3ce11]', slot2_suit=True))
            save = self.milestone(text, slots={'1': row(host, own, True), '2': row(friend, suit, False)},
                                  session={**json.loads(json.dumps(FIRST)), 'hulls': {'2': ship}})
            result, session, _ = self.with_hull(save)
            self.assertEqual((result['outcome'], session['player_ship'], session['continue']['slots']['2'].get('suit')), ('ready', own, ship))
        for flies in (True, False):   # player 1 flew player 2's start ship last (swapped in the game): theirs, no new one far away
            with self.subTest('swapped before', flies=flies):
                self.setUp()
                text = self.riding('player', True)
                save = self.milestone(text if flies else self.off_the_tree(text), slots={'1': row(host, own, True), '2': row(friend, ship, not flies)},
                                      session={**json.loads(json.dumps(FIRST)), 'player_ship': ship, 'hulls': {'2': own}})
                result, session, _ = self.with_hull(save)
                self.assertEqual((result['outcome'], session['player_ship'], session['hulls'], session.get('late_slots')),
                                 ('ready', own, {'2': ship}, None))
        for two, three in ((row(friend, ship, True), row(third, ship, True)), (row(friend, suit, False), row(third, None, True))):
            with self.subTest('three players', two=two['ship']):   # two flew the same one last; or the third has none, and the suit's is free
                self.setUp()
                first = {**json.loads(json.dumps(FIRST)), 'players': 3}
                first['hulls'] = {'2': ship, '3': '000000000016fbe2'}
                first['slots']['3'] = json.loads(json.dumps(first['slots']['2']).replace('"slot": 2', '"slot": 3').replace('_P2', '_P3'))
                text = self.off_the_tree(self.riding('player', True) if two['ship'] == ship else suited('player', True))
                save = self.milestone(text, slots={'1': row(host, own, True), '2': two, '3': three}, session=first, recipe=dict(RECIPE, players=3))
                result, session, _ = self.with_hull(save)
                self.assertEqual((result['outcome'], session['player_ship']), ('ready', own))
                self.assertEqual(session['continue']['slots']['2'].get('suit') or session['hulls']['2'], ship)
                self.assertEqual(session['hulls']['3'], milestone.late_hull(3))

    def test_a_ship_given_to_another_player_stays_theirs(self):
        """25 Dec: player 2 stood on foot and gave the ship they flew last to player 3 (refused for everybody until then) or
        to player 1 (the continue took it back): the continue leaves it with its new owner and gives player 2 one of their
        own; without the game's data and another ship of theirs only the gift to player 1 goes back, as before."""
        backup = ['<component class="ship_s" macro="ship_ter_s_fighter_01_a_macro" owner="x4lan_player2" id="[0x4dd40]">',
                  '<offset/>', '</component>']
        for owner in ('x4lan_player3', 'player'):
            with self.subTest(owner=owner):
                self.setUp()
                logs = []
                with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
                    result, _ = self.prepare(self.walking_sold_save(owner, extra_ships=backup, mode='factions'), log=logs.append)
                self.assertEqual(result['outcome'], 'ready')
                session = json.loads((self.root / 'new/session.json').read_text())
                self.assertEqual(session['hulls']['2'], '000000000004dd40')
                self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
                self.assertTrue(any(f'belongs to {owner} (on foot at save); continuing with owned ship 000000000004dd40' in line
                                    for line in logs), logs)
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            self.setUp()
            with self.assertRaisesRegex(SystemExit, 'belongs to x4lan_player3'):
                self.prepare(self.walking_sold_save('x4lan_player3', mode='factions'))
            self.setUp()
            result, _ = self.prepare(self.walking_sold_save('player', mode='factions'))
            self.assertEqual((result['outcome'], json.loads((self.root / 'new/session.json').read_text())['hulls']['2']),
                             ('ready', '000000000003ce11'))
        self.assertEqual([milestone.company_of(k, {'recipe': {'companies': '3=2,4=1'}}, 'factions') for k in (1, 2, 3, 4, 5)],
                         ['player', 'x4lan_player2', 'x4lan_player2', 'player', 'x4lan_player5'])
        self.assertEqual(milestone.company_of(2, {}, 'coop'), 'player')

    def test_walking_slot_with_empty_ship_row_recovers_owned_ship_and_late_hull(self):
        """Slot 2 stood on foot and sold its ship, then the wharf dismantled it before save so
        SAVE_SLOT wrote `ship=- walking=1` (sidecar ship=None, parked player not in save XML). Continue enters
        Tier 1 (another owned ship) or Tier 2 (replacement hull via X4LAN_LateHulls) while preserving inventory,
        research, active mission, and on-foot room — and still refuses truly missing/corrupt rows."""
        _, _, _, session_start = milestone.tools()
        # Tier 1 (coop): the exact reported shape (ship=None, walking=True, dismantled ship absent from save, spare player ship)
        coop_backup = ['<component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x4bb20]">',
                       '<offset/>', '</component>']
        logs = []
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, _ = self.prepare(
                self.walking_sold_save('boron', extra_ships=coop_backup, mode='coop', ship_present=False, slot2_row_ship=None),
                log=logs.append,
            )
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], '000000000004bb20')
        self.assertEqual(session['slots']['2']['ship'], 'ship_arg_s_fighter_01_a_macro')
        self.assertNotIn('late_slots', session)
        self.assertNotIn('late', session['continue'])
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 2}])
        self.assertEqual(session['continue']['slots']['2']['active'], [1, 'plot'])
        self.assertTrue(any('had no ship at save (sold or dismantled) (on foot at save); continuing with owned ship 000000000004bb20'
                            in line for line in logs), logs)

        # Tier 1 (factions, slot 2 came from a template/late session): must NOT be misclassified as still_late
        self.setUp()
        p2_backup = ['<component class="ship_m" macro="ship_ter_m_trans_container_01_a_macro" owner="x4lan_player2" id="[0x4aa10]">',
                     '<offset/>', '</component>']
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            result, _ = self.prepare(
                self.walking_sold_save('terran', extra_ships=p2_backup, mode='factions', ship_present=False,
                                       slot2_row_ship=None, slot2_was_late=True),
            )
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], '000000000004aa10')
        self.assertNotIn('late', session['continue'])
        self.assertNotIn('late', session['slots']['2'])
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 2}])
        self.assertEqual(session['continue']['slots']['2']['research'], ['research_radioreceiver'])

        # Tier 2 (coop, ship=None, walking=True, ZERO other owned ships): deterministic replacement hull via late_slots
        self.setUp()

        class FakeCatalog:
            def record(self, sid):
                return {'player': {'blueprints': [], 'research': []}}

            def defaults(self, sid):
                return {'blueprints': [], 'research': []}

        fake_tpl = {
            'ship': {'macro': 'ship_ter_s_fighter_01_a_macro', 'equipment': [], 'ammunition': {}, 'software': [],
                     'thrusters': [], 'groups': [], 'units': {}, 'crew': []},
            'place': {'sector': 'cluster_100_sector001_macro', 'zone': 'zone_001_cluster_100_sector001_macro',
                      'x': 100.0, 'y': 200.0, 'z': 300.0, 'yaw': 45.0, 'near': True},
            'class': 'b',
        }
        logs = []
        with mock.patch.object(session_start.gamestarts, 'galaxy_of', return_value='xu_ep2_universe_macro'), \
             mock.patch.object(session_start.gamestarts, 'template', return_value=fake_tpl), \
             mock.patch.object(session_start.gamestarts, 'per_player_refusal', return_value=None), \
             mock.patch.object(session_start, 'hq_plot', return_value=None):
            result, _ = self.prepare(
                self.walking_sold_save('boron', extra_ships=(), mode='coop', ship_present=False, slot2_row_ship=None),
                log=logs.append, catalog=FakeCatalog(),
            )
        self.assertEqual(result['outcome'], 'ready')
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual(session['hulls']['2'], milestone.late_hull(2))
        self.assertEqual(session['late_slots'], [2])
        self.assertNotIn('late', session['continue'])
        self.assertTrue(session['slots']['2']['late'])
        self.assertIsNone(session['slots']['2']['kit'])
        self.assertEqual(session['continue']['slots']['2']['foot']['room'], '0000000000000078')
        self.assertEqual(session['continue']['slots']['2']['inventory'], [{'ware': 'weapon_x', 'amount': 2}])
        self.assertTrue(any('had no ship at save (sold or dismantled) (on foot at save, no other owned ships); spawning replacement'
                            in line for line in logs), logs)

        # Corrupt/missing row (NO SAVE_SLOT row and NO saved player object): a new ship too; refused where none can be made
        self.setUp()
        rows_missing = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []}}
        with mock.patch.object(milestone, 'game_data_root', lambda *args, **kw: None):
            with self.assertRaisesRegex(SystemExit, 'slot 2: the milestone names no ship for it \\(no SAVE_SLOT row and no saved player object and no'):
                self.prepare(self.milestone(save_text(1), slots=rows_missing))

    def test_player1_walking_with_no_ship_continues_where_they_stood(self):
        """If slot 1 stood on foot in a walkable room and sold/dismantled its last controlled ship (SAVE_SLOT ship=-,
        no lastcontrolled ship in save), continue starts slot 1 where it stood, in the company's other ship or a new one."""
        text = save_text(2, p1_in_ship=False, p1_last=None, p1_place=('room', 'room_ter_corridor_01_macro'))
        rows = {'1': {'player': '0000000000069539', 'ship': None, 'walking': True, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': []}}
        for own in ('player', 'argon'):   # their scout is still theirs; it was sold
            self.setUp()
            logs = []
            now = text.replace('macro="ship_arg_s_scout_01_a_macro" owner="player"', f'macro="ship_arg_s_scout_01_a_macro" owner="{own}"')
            with self.new_ship():
                result, _ = self.prepare(self.milestone(now, slots=rows), log=logs.append)
            self.assertEqual(result['outcome'], 'ready')
            session = json.loads((self.root / 'new/session.json').read_text())
            if own == 'player':
                self.assertEqual((session['player_ship'], session.get('late_slots')), ('0000000000069534', None))
            else:
                self.assert_player1_stands_with_a_new_ship(session)
            self.assertTrue(any('slot 1 walks where it stood (room 0000000000000078), its ship' in line for line in logs), logs)
        for row in (None, {**rows['1'], 'walking': False}):   # no row, or one that says seated: refused until 25 Dec
            self.setUp()
            logs = []
            with self.new_ship():
                result, _ = self.prepare(self.milestone(now, slots={'2': rows['2'], **({'1': row} if row else {})}), log=logs.append)
            self.assertEqual(result['outcome'], 'ready')
            self.assert_player1_stands_with_a_new_ship(json.loads((self.root / 'new/session.json').read_text()))
            self.assertTrue(any('player 1 stands on foot in the save: as the save has it' in line for line in logs), logs)


class HostTests(unittest.TestCase):
    def test_a_hosted_game_from_a_milestone_is_made_once_and_kept(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'native').mkdir()
            (root / 'native/x4lan_gate_64.dll').write_bytes(b'gate')
            kit = mock.Mock(gate_dll=root / 'native/x4lan_gate_64.dll', sessions=root / 'sessions')
            save = root / f'{NAME}.xml.gz'
            save.write_bytes(b'save')
            (root / f'{NAME}.json').write_text(json.dumps({'format': 'X4LAN_MILESTONE_SAVE_1', 'name': NAME, 'session': {'players': 2}}))
            made = []

            def prepare(o, log=print):
                made.append(o)
                (o.out / 'overlay').mkdir(parents=True)
                (o.out / 'session-save.xml.gz').write_bytes(b'continued')
                (o.out / 'overlay/play-recipe.json').write_text(json.dumps({'players': 2, 'gate_dll_sha': netkit.sha256_file(kit.gate_dll)}))
                return {'outcome': 'ready'}
            self.assertEqual(netkit.milestone_players(save), 2)
            files = netkit.milestone_session(kit, save, 2, prepare=prepare)
            self.assertEqual((files.players, files.snapshot.name), (2, 'session-save.xml.gz'))
            self.assertTrue(files.overlay.parent.name.startswith('continue-r-'))   # the ships at rest
            # ...with story copies that give their waiting steps the players' new objects (a session made before is not taken)
            self.assertTrue(files.overlay.parent.name.endswith(f'-{netkit.CONTINUE_COPIES}'))
            self.assertFalse(made[0].keep_flight)
            again = netkit.milestone_session(kit, save, 2, prepare=prepare)
            self.assertEqual((len(made), again.overlay), (1, files.overlay))
            flying = netkit.milestone_session(kit, save, 2, prepare=prepare, keep_flight=True)   # x4ls host --keep-flight: its own
            self.assertTrue(flying.overlay.parent.name.startswith('continue-f-') and made[-1].keep_flight and len(made) == 2)
            with self.assertRaisesRegex(SystemExit, 'by 2 to 8 players, not 1'):
                netkit.milestone_session(kit, save, 1, prepare=prepare)
            more = netkit.milestone_session(kit, save, 3, prepare=prepare)   # a new player (add-player, 9 Dec): its own session
            self.assertEqual((made[-1].players, made[-1].new_start, len(made)), (3, None, 3))
            self.assertTrue(more.overlay.parent.name.endswith(f'-{netkit.CONTINUE_COPIES}-p3-own'))
            with self.assertRaisesRegex(SystemExit, 'drop-in'):
                netkit.milestone_session(kit, save, 2, open_slots=(3,), prepare=prepare)

    def test_another_release_with_the_same_gate_dll_makes_the_copy_again(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'gate.dll').write_bytes(b'gate')
            kit = mock.Mock(gate_dll=root / 'gate.dll', sessions=root / 'sessions', kind='release', release='1.0')
            save = root / f'{NAME}.xml.gz'
            save.write_bytes(b'save')
            (root / f'{NAME}.json').write_text(json.dumps({'format': 'X4LAN_MILESTONE_SAVE_1', 'name': NAME, 'session': {'players': 2}}))
            made = []

            def prepare(o, log=print):
                made.append(kit.release)
                (o.out / 'overlay').mkdir(parents=True)
                (o.out / 'session-save.xml.gz').write_bytes(kit.release.encode())
                (o.out / 'overlay/x4lane-manifest.json').write_text('{}')
                (o.out / 'overlay/play-recipe.json').write_text(json.dumps({'players': 2, 'gate_dll_sha': netkit.sha256_file(kit.gate_dll)}))
            for release, times in (('1.0', ['1.0']), ('1.0', ['1.0']), ('1.1', ['1.0', '1.1']), ('1.1', ['1.0', '1.1'])):
                kit.release = release
                self.assertEqual(len(netkit.continued_sessions(kit)), int(release in made))   # an X4 waits with no old one
                files = netkit.milestone_session(kit, save, 2, prepare=prepare, log=lambda *_: None)
                self.assertEqual((made, files.snapshot.read_bytes()), (times, release.encode()))
            self.assertEqual(len(list(kit.sessions.iterdir())), 1)   # in the old one's place

    def test_milestone_session_retries_transient_windows_rename_permission_error(self):
        """Transient PermissionError [WinError 5] renaming continue-*.new-* -> continue-* retries and succeeds."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'native').mkdir()
            (root / 'native/x4lan_gate_64.dll').write_bytes(b'gate')
            kit = mock.Mock(gate_dll=root / 'native/x4lan_gate_64.dll', sessions=root / 'sessions')
            save = root / f'{NAME}.xml.gz'
            save.write_bytes(b'save')
            (root / f'{NAME}.json').write_text(json.dumps({'format': 'X4LAN_MILESTONE_SAVE_1', 'name': NAME, 'session': {'players': 2}}))

            def prepare(o, log=print):
                (o.out / 'overlay').mkdir(parents=True)
                (o.out / 'session-save.xml.gz').write_bytes(b'continued')
                (o.out / 'overlay/play-recipe.json').write_text(json.dumps({'players': 2, 'gate_dll_sha': netkit.sha256_file(kit.gate_dll)}))
                return {'outcome': 'ready'}

            real_rename = Path.rename
            calls = [0]

            def flaky_rename(self_path, target):
                calls[0] += 1
                if calls[0] <= 2:
                    raise PermissionError(13, 'Access is denied', str(self_path))
                return real_rename(self_path, target)

            with mock.patch.object(Path, 'rename', flaky_rename), \
                 mock.patch.object(netkit.time, 'sleep', lambda _: None):
                files = netkit.milestone_session(kit, save, 2, prepare=prepare)
            self.assertEqual((calls[0], files.players, files.snapshot.name), (3, 2, 'session-save.xml.gz'))
            self.assertNotIn('.new-', files.overlay.parent.name)

    def test_fused_single_pass_skips_second_save_look_and_hashes_on_the_fly(self):
        """Fused _LookTap extracts header + places + components + FOOT_SCRIPT during the single reference scan
        (0 save_look.look calls), gz_writer hashes the output save on the fly (matching sha256_file), and when
        subprocess.run is unpatched build_play_overlay.main runs in-process with --snapshot-sha."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            save = root / f'{NAME}.xml.gz'
            with gzip.open(save, 'wb') as f:
                f.write(save_text(2).encode())
            body = save.read_bytes()
            sidecar = {
                'format': 'X4LAN_MILESTONE_SAVE_1',
                'name': NAME,
                'kind': 'milestone',
                'tick': 540,
                'file': save.name,
                'bytes': len(body),
                'sha256': hashlib.sha256(body).hexdigest(),
                'prepared': True,
                'session': json.loads(json.dumps(FIRST)),
                'recipe': dict(RECIPE),
                'slots': {
                    '1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                    '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'inventory': [], 'research': []},
                },
            }
            (root / f'{NAME}.json').write_text(json.dumps(sidecar), encoding='utf-8')
            dll = root / 'gate.dll'
            dll.write_bytes(b'gate')
            out = root / 'out'
            logs = []
            bpo, _, _, _ = milestone.tools()
            import native_gate_save_look as look_mod
            look_calls = []
            real_look = look_mod.look

            def spy_look(*args, **kwargs):
                look_calls.append(args)
                return real_look(*args, **kwargs)

            seen_argv = []

            def fake_bpo_main(argv):
                seen_argv.append(list(argv))
                ov = Path(argv[argv.index('--out') + 1])
                ov.mkdir(parents=True, exist_ok=True)
                (ov / 'play-recipe.json').write_text('{}', encoding='utf-8')
                return 0

            with mock.patch.object(look_mod, 'look', side_effect=spy_look), \
                 mock.patch.object(bpo, 'main', side_effect=fake_bpo_main):
                result = milestone.prepare(milestone.ContinueOptions(milestone=save, gate_dll=dll, out=out), log=logs.append)
            self.assertEqual(result['outcome'], 'ready')
            self.assertEqual(look_calls, [])
            out_save = out / milestone.SESSION_SAVE
            sess = json.loads((out / 'session.json').read_text(encoding='utf-8'))
            self.assertEqual(sess['snapshot']['sha256'], netkit.sha256_file(out_save))
            self.assertEqual(sess['snapshot']['bytes'], out_save.stat().st_size)
            self.assertEqual(len(seen_argv), 1)
            self.assertIn('--snapshot-sha', seen_argv[0])
            self.assertEqual(seen_argv[0][seen_argv[0].index('--snapshot-sha') + 1], sess['snapshot']['sha256'])


if __name__ == '__main__':
    unittest.main()
