"""A resync's save goes to the server whole and at once, at the size saves really have.

The tries this replaces were tested with saves of 2 MB, in which nearly every line stayed as it was. A long game's save is
some 400 MB of XML; between two resyncs nearly every ship in it has moved, and X4 has numbered every object anew."""
import json
import random
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))

import netplay_fakes as fakes  # noqa: E402
from lockstep.launcher import milestone, netkeep, nethost, netkit, netplay, savepack  # noqa: E402

BLOCKS = 25                  # 16 MB of XML each: 400 MB, as a game of some twenty hours has
SHIPS = 12_000               # in one block
MOVED = 0.93                 # of them, between the two saves
OLD_ID, NEW_ID, CODE = 'c' * 16, 'd' * 16, 'ABCD-EFGH'


def equipment(rng):
    """What one of a hundred kinds of ship carries: gzip looks 32 KB back and seldom finds the same kind there, xz does."""
    word = lambda: ''.join(rng.choice('aeiklmnorstu') for _ in range(9))   # noqa: E731
    return ''.join(f'<connection connection="con_{what}_01" macro="con_{what}">\n<component class="{what}" macro="{what}_{word()}_m_{word()}_01_mk1_macro"/>\n'
                   '</connection>\n' for what in ('shieldgenerator', 'turret', 'weapon', 'dockingbay')) + (
        f'<ammunition>\n<available>\n<item macro="countermeasure_{word()}_01_macro" amount="4"/>\n</available>\n</ammunition>\n'
        f'<software wares="software_{word()}mk1 software_{word()}mk1 software_flightassistmk1"/>\n</component>\n')


KINDS = [equipment(random.Random(kind)) for kind in range(97)]


def block_of_ships(rng, places=None):
    """(XML, places): 16 MB of ships as a save has them, some 1,200 bytes each and most of it the same words every time.
    places: the ones of the save before; most ships are somewhere else since, a few are gone and a few are new, and X4 has
    numbered all of them anew at its load."""
    number, rows, now, numbers = rng.random, [], [], rng.sample(range(SHIPS * 4), SHIPS * 2)
    for k in range(SHIPS):
        old = places[k] if places else None
        if old and number() >= MOVED:
            place = old
        else:
            place = (f'x="{number() * 9e5 - 4.5e5:.3f}" y="{number() * 4e4 - 2e4:.3f}" z="{number() * 9e5 - 4.5e5:.3f}"/>\n'
                     f'<rotation yaw="{number() * 360 - 180:.5f}" pitch="{number() * 180 - 90:.5f}" roll="{number() * 360 - 180:.5f}"/>',
                     f'<hull value="{number() * 9000:.1f}"/><shield value="{number() * 4000:.1f}" time="{number() * 9e4:.3f}"/>')
        now.append(place)
        if places and number() < 0.004:
            continue
        for _ in range(2 if places and number() < 0.004 else 1):
            rows.append(f'<component class="ship_{"smlx"[k & 3]}" macro="ship_faction{k % 13}_{k % 41:02d}_a_macro" connection="space" '
                        f'code="{chr(65 + k % 26)}{chr(65 + k // 26 % 26)}Q-{k % 1000:03d}" owner="faction{k % 13}" id="[0x{numbers[2 * k] * 16 + 4096:x}]">\n'
                        f'<offset>\n<position {place[0]}\n</offset>\n{place[1]}\n<connections>\n<connection connection="con_engine_01" macro="con">\n'
                        f'<component class="engine" macro="engine_mk{k % 3}_macro" id="[0x{numbers[2 * k + 1] * 16 + 4096:x}]"/>\n</connection>\n</connections>\n'
                        + KINDS[k % 97])
    return ''.join(rows).encode('ascii'), now


def write_pair(folder):
    """(before, after): two saves of one long game as this launcher writes them, some minutes of play apart. Each block's
    digits are changed about, so that no block repeats another."""
    rng = random.Random(20261223)
    first, places = block_of_ships(rng)
    second, _ = block_of_ships(rng, places)
    paths = folder / 'before.xml.gz', folder / 'after.xml.gz'
    for path, block in zip(paths, (first, second)):
        out = milestone._ParallelGzip(path, 1, 4)
        turn = random.Random(7)
        out.write(b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<universe>\n')
        for _ in range(BLOCKS):
            digits = list(b'0123456789')
            turn.shuffle(digits)
            out.write(block.translate(bytes.maketrans(b'0123456789', bytes(digits))))
        out.write(b'</universe>\n</savegame>\n')
        out.close()
    return paths


class Master:
    """A server that takes a game and its files."""

    def __init__(self):
        self.files, self.whole, self.deleted = {}, None, []

    def create_game(self, name, public, release, players_max, save_sha256, continues=None, **more):
        return {'game_id': NEW_ID, 'code': CODE, 'secret': 'a' * 32, 'host_ticket': 'b' * 32, 'file_caps': {netkit.SESSION_SAVE: 512 << 20}}

    def upload(self, game_id, secret, name, path):
        self.files[name] = Path(path).stat().st_size
        if name == netkit.SESSION_SAVE:
            with open(path, 'rb') as handle:
                self.whole = savepack.read_header(handle)

    def heartbeat(self, game_id, auth, tick=0, state='lobby'):
        pass

    def delete(self, game_id, secret):
        self.deleted.append(game_id)


class SecondThread:
    """How long a second Python thread is kept waiting while something else runs: the launcher's own next steps."""

    def __enter__(self):
        self.rounds, self.longest, self.ended = 0, 0.0, threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()
        return self

    def run(self):
        last = time.perf_counter()
        while not self.ended.is_set():
            time.sleep(0)
            now = time.perf_counter()
            self.longest, last, self.rounds = max(self.longest, now - last), now, self.rounds + 1

    def __exit__(self, *exc):
        self.ended.set()
        self.thread.join(5)


class TheSaveOfALongGame(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.tmp.cleanup)
        cls.root = Path(cls.tmp.name)
        cls.before, cls.after = write_pair(cls.root)
        began = time.monotonic()
        savepack.pack(cls.after, cls.root / 'alone.pack')
        cls.alone = time.monotonic() - began
        cls.size = (cls.root / 'alone.pack').stat().st_size

    def tearDown(self):
        nethost.cancel_pre_upload(lambda *_: None)
        netkit.drop_packs_ahead()
        netkeep.drop_all()

    def pre_upload(self, ahead):
        """One resync's upload beside X4's leave, as the host's launcher makes it. ahead: the pack was started at the save."""
        root = Path(tempfile.mkdtemp(dir=self.root))
        overlay = root / 'overlay'
        overlay.mkdir()
        recipe = {'players': 2, 'mode': 'coop', 'open': [], 'minutes': 0,
                  'session': {'base_start': 'x4ep1_gamestart_discover', 'snapshot': {'path': str(self.after)}}}
        (overlay / 'play-recipe.json').write_text(json.dumps(recipe), encoding='utf-8')
        files = netkit.SessionFiles(overlay=overlay, snapshot=self.after, recipe=recipe, players=2, sha256=netkit.sha256_file(self.after))
        kit = types.SimpleNamespace(gate_dll=root / 'gate.dll', sessions=root / 'sessions', release='0.29.5', kind='checkout')
        kit.gate_dll.write_bytes(b'dll')
        # what a round tells the next one: its game, and the save it began with
        info = {'game_id': OLD_ID, 'secret': 's' * 32, 'base_save': str(self.before), 'base_save_sha256': netkit.sha256_file(self.before)}
        config = netplay.FlowConfig(kit=kit, release='0.29.5', master_url='http://example.invalid', port=47200, rejoin=info)
        netkeep.park(netkeep.Kept((47200, 47200), None, None, lambda _: None, reach={'tcp': True, 'udp': True, 'ip': '192.0.2.1'},
                                  echo=(True, 12), pings={'eu': 20}))
        master, said = Master(), []
        with mock.patch.object(netkit, 'milestone_session', return_value=files), \
                mock.patch.object(netkit, 'session_unlimited', lambda k, f, l: f), \
                mock.patch.object(nethost.session, 'adaptive_window', return_value=True):
            began = time.monotonic()
            if ahead:
                lobby = types.SimpleNamespace(flow=types.SimpleNamespace(session_info={'rejoin': info}), kit=kit, log=said.append,
                                              o=types.SimpleNamespace(master_url='http://example.invalid'), work_folder=lambda: root / 'work',
                                              game=types.SimpleNamespace(install=None))
                from lockstep.launcher import netlobby
                netlobby.LobbyBackend.prepare_ahead(lobby, {'save': self.after, 'players': 2}).join(60)
            pre = nethost.start_pre_upload(
                config=config, net={'masterclient': types.SimpleNamespace(MasterError=fakes.MasterError)}, master_fn=lambda: (master, ''),
                saved={'save': self.after, 'players': 2, 'game_name': 'Friday', 'names': {1: 'Host', 2: 'Wing'}},
                request=netplay.parse_request('CONTINUE|0|0123456789abcdef|Friday|slot=1'), rejoin_info=info,
                work_dir=root / 'work', chat_name='Host', log=said.append)
            with SecondThread() as beside:
                self.assertTrue(pre.done.wait(400), said)
            took = time.monotonic() - began
        self.assertTrue(pre.ok, said)
        return took, master, said, beside

    def test_the_save_is_as_large_as_a_real_one(self):
        """A real one of that length: 400 MB of XML, 52 MB as the launcher writes it, 21 MB packed."""
        text, written = int.from_bytes(self.after.read_bytes()[-4:], 'little'), self.after.stat().st_size
        print(f'\n{text} bytes of XML, {written} written, {self.size} packed in {self.alone:.1f} s', file=sys.stderr)
        self.assertGreater(text, 330 << 20)
        self.assertGreater(written, 40 << 20)
        self.assertGreater(self.size, 16 << 20)
        self.assertLess(self.size, 30 << 20)

    def test_a_resyncs_upload_needs_no_longer_than_the_pack_alone(self):
        for ahead in (False, True):
            with self.subTest(ahead=ahead):
                took, master, said, _ = self.pre_upload(ahead)
                print(f'\nahead {ahead}: the pack alone {self.alone:.1f} s, the resync\'s upload {took:.1f} s, '
                      f'{self.after.stat().st_size} -> {master.files[netkit.SESSION_SAVE]} bytes', file=sys.stderr)
                self.assertLess(took, 3 * self.alone + 3, said)
                self.assertEqual(master.whole['format'], savepack.HEADER_FORMAT)
                self.assertEqual(master.files[netkit.SESSION_SAVE], self.size)


if __name__ == '__main__':
    unittest.main()
