"""A friend who came in by the waiting room (the safe way to join, waitroom.py) and the reports of the host's round: neither
his name, nor his name's key, nor what he typed into his own custom start stands in one, whatever 'Include username in
reports' says: the pieces at an autosave, and the whole report at the game's end.

Run: python -m unittest tests.test_report_waiting_room (from the repository root)."""
import json
import sys
import unittest
import zipfile
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tests')]

from lockstep.launcher import customstarts, letin, netlobby, rejoin, report, savedgames, waitroom  # noqa: E402
from test_savereport import RUN, InTheFlow as Flow, grow, rows, wait_for  # noqa: E402

NAME, SHIP, START = 'Fennimoor', 'Zwieselbart', 'Quillhaven'
SECRET, HELD = '5ec7e75ec7e75ec7e75ec7e75ec7e75e', 'c0dec0dec0dec0dec0dec0dec0dec0de'
CARD = {'card': customstarts.CARD_FORM, 'name': START, 'sha256': 'ab' * 32, 'ships': [{'name': SHIP}]}


class WholeReport(Flow):
    def reports(self, names_on):
        """The texts of every report of a round in which a friend waited, and with whom it went on."""
        texts, module = [], self.master.module()
        send = module.MasterClient.send_report

        def kept(client, path, *args, **more):
            with zipfile.ZipFile(path) as z:
                texts.extend(f'{name}\n' + z.read(name).decode('utf-8', 'replace') for name in z.namelist())
            return send(client, path, *args, **more)
        module.MasterClient.send_report, self.master.module = kept, lambda: module
        flow, folder = self.game(), self.local / 'runs' / RUN
        flow.report_name_on = lambda: names_on
        said, now = [], [100.0]

        def log(text):
            said.append(text)
            grow(folder / 'launcher.log', f'05:16:27 {text}\n')
        room = waitroom.LanRoom(SimpleNamespace(), manifest={}, keys={'2': savedgames.name_key('Ben')}, players=2, log=log,
                                clock=lambda: now[0]).start()
        with mock.patch.object(waitroom, 'brings', lambda *_: (START, CARD)):
            for ready in (False, True):
                room.knock({'friend': 'ab' * 16, 'name': NAME, 'room_ready': ready, 'card': CARD})
        door = letin.Door(room, clock=lambda: now[0], log=log)
        for _ in range(letin.SAY_S + 2):
            view = door.look('play', True)
            now[0] += 0.5
        self.assertIn(NAME, view['text'])                    # the players' chat line; X4's own rows of it:
        grow(self.log, f'[X4LAN] NATIVE_GATE CHAT_LOCAL kind=notice text=Waiting%20room%3A%20the%20host%20lets%20{NAME}%20in\n'
                       '[X4LAN] NATIVE_GATE ROOM_SAID all=true\n')
        self.autosave(flow)
        door.look('saving', True)
        info = {'role': 'host', 'slot': 1, 'name': '', 'players': 2, 'names': {'2': 'Ben'}, 'seated': {'2': 'Ben'}, 'game_id': '0e786a27',
                'secret': SECRET, 'token': SECRET}
        result = {'outcome': 'resync', 'rejoin': {'role': 'host', 'save_id': 'a' * 16, 'save_players': 2, 'desync': None}}
        with mock.patch.object(door, 'holder', lambda: {'game_id': '0e786a28', 'secret': HELD}):
            netlobby.out_of_the_room(SimpleNamespace(session_info={'wait_room': door}), result, info)
        netlobby.note_next_round(result, info)
        self.assertEqual(result['rejoin']['friends'][0]['card'], CARD)       # the next round has all of it
        self.assertIn('out of the waiting room', self.next_round(result, info, log, said))
        (folder / 'summary.json').write_text(netlobby.written(result))
        grow(self.log, rows(400, 50))
        flow.backend.busy = False
        flow.session_over.set()
        flow.game_over(result, folder)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2 and len(self.master.logs) == 2))
        self.assertEqual([sent['kind'] for sent in self.master.sent], ['session', 'ended'])
        return texts + [self.master.whole_log(code, name) or '' for code, name in list(self.master.logs)]

    @staticmethod
    def next_round(result, info, log, said):
        rejoin.next_info(result, dict(info), log)
        return said[-1]

    def check(self, names_on):
        texts = self.reports(names_on)
        whole = '\n'.join(texts)
        self.assertIn('a friend waits in place 3', whole)                     # his rows are there, without him
        self.assertTrue(any('"rejoin_info"' in text for text in texts), [text[:60] for text in texts])   # so is the round's summary
        for value in (NAME, SHIP, START, savedgames.name_key(NAME), SECRET, HELD):
            with self.subTest(value=value, names_on=names_on):
                self.assertNotIn(value.lower(), whole.lower())

    def test_with_the_players_name_switched_off(self):
        self.check(False)

    def test_with_the_players_name_switched_on(self):
        self.check(True)


class Keys(unittest.TestCase):
    def test_the_keys_of_a_game_in_every_spelling(self):
        for text in (json.dumps({'secret': SECRET}), json.dumps({'secret': SECRET}, indent=2), json.dumps(json.dumps({'token': SECRET})),
                     f'secret={SECRET}', f'ticket: {SECRET}'):
            self.assertNotIn(SECRET, report.Scrubber().apply(text), text)


def load_tests(loader, _tests, _pattern):
    """This file's own tests only: the made-up game it borrows runs its own in tests/test_savereport.py."""
    return unittest.TestSuite([loader.loadTestsFromTestCase(Keys), WholeReport('test_with_the_players_name_switched_off'),
                               WholeReport('test_with_the_players_name_switched_on')])


if __name__ == '__main__':
    unittest.main()
