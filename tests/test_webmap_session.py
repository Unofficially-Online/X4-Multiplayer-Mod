"""One session, from the play monitor's X4 log tail to the same loopback URL."""
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import profile, progress, progresswin, session  # noqa: E402
from lockstep.webmap import MapStore, playing  # noqa: E402


def sample(slot, tick=60):
    return {'source_slot': slot, 'sync_state': 'in_sync', 'mode': 'coop', 'tick': tick,
            'players': [{'slot': slot, 'ship_code': f'ABC-00{slot}', 'speed': slot * 10, 'x': 300, 'z': -20}]}


def line(row):
    return '[General] 123.00 ' + playing.MARKER + json.dumps(row) + '\n'


def get(url):
    with urlopen(url, timeout=3) as response:
        return json.load(response)


class TestSessionMap(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.save = self.root / 'session.xml'
        self.save.write_text('<savegame><info><save name="This game"/></info><universe/></savegame>')
        self.enterContext(patch.dict(os.environ, {'X4LS_WEBMAP': '1', 'X4LS_CLIENT_MAPS': ''}))

    def test_lobby_flag_is_scoped_to_one_launch(self):
        from lockstep.launcher import __main__, lobby
        os.environ.pop('X4LS_WEBMAP')
        def run(options):
            self.assertIn('native_gate_webmap_log = true', session.client_tail())
            return {'outcome': 'closed'}
        with patch.object(lobby, 'run', run):
            self.assertEqual(__main__.main(['lobby', '--webmap']), 0)
        self.assertNotIn('X4LS_WEBMAP', os.environ)

    def test_opt_in_and_loading_window(self):
        self.assertIn('native_gate_webmap_log = true', session.client_tail())
        os.environ['X4LS_WEBMAP'] = '0'
        self.assertNotIn('native_gate_webmap_log', session.client_tail())
        with session.local_webmap(None, [], self.fail) as send:
            self.assertIsNone(send)
        for compact in (True, False):
            snap = dict(state='active', map_port=24567)
            x, y, w, h = dict(progresswin.controls(snap, 600, compact))['webmap']
            self.assertEqual(progresswin.hit_control(snap, 600, compact, x+w//2, y+h//2, 1), 'webmap')
            for port in (None, '24567', 1, 99999):
                self.assertNotIn('webmap', dict(progresswin.controls(dict(snap, map_port=port), 600, compact)))

    def test_no_other_session_fallback_and_no_stale_file(self):
        stray = self.root / 'live-map.json'
        stray.write_text(json.dumps(sample(1)))
        store = MapStore(lanes_dir=self.root, live_file=self.root/'missing.json', save_path=self.save)
        store.refresh_once()
        self.assertEqual(store.get_live_dict()['server']['sync_state'], 'save_only')
        os.utime(stray, (1, 1))
        store = MapStore(live_file=stray, save_path=self.save)
        store.refresh_once()
        self.assertEqual(store.get_live_dict()['server']['sync_state'], 'save_only')

    def test_only_open_live_local_contact_and_parse_on_demand(self):
        view = SimpleNamespace(map_port=None)
        with playing.offer(self.save, {3: 2}, lambda text: None, view, self.root):
            url = f'http://127.0.0.1:{view.map_port}/'
            path = next(self.root.glob('*.port'))
            key = path.read_text()
            with patch('webbrowser.open') as browser:
                path.write_text('other-session')
                with self.assertRaises(SystemExit):
                    playing.open_current(self.root)
                browser.assert_not_called()
                path.write_text(key)
                playing.open_current(self.root)
                browser.assert_called_once_with(url)
            self.assertFalse(get(url+'health')['has_map'])
            self.assertEqual(get(url+'api/live.json')['server']['sync_state'], 'save_only')
            self.assertTrue(get(url+'health')['has_map'])
        self.assertIsNone(view.map_port)
        self.assertFalse(path.exists())

    def test_unavailable_map_does_not_break_play_or_swallow_errors(self):
        logs = []
        with self.assertRaisesRegex(RuntimeError, 'game error'):
            with playing.offer(self.save, {1: 1}, logs.append, progress, self.save) as send:
                self.assertIsNone(send)
                raise RuntimeError('game error')
        self.assertIn('unavailable', logs[0])

    def test_feed_slot_checks_stale_fallback_recovery_and_three_local_clients(self):
        store = MapStore(save_path=self.save)
        feed = store.pilot_feed = playing.PilotFeed({1: 1, 3: 2, 4: 3})
        def live():
            store.refresh_once()
            return store.get_live_dict()
        with patch.object(playing, 'time', SimpleNamespace(monotonic=lambda: now)):
            now = 100
            feed.line(3, line(sample(3)))
            feed.line(3, playing.MARKER + '{')
            row = sample(2)
            row['players'][0]['x'] = 'NaN'
            feed.line(3, line(row))
            self.assertEqual(live()['server']['sync_state'], 'save_only')
            for lane, slot in feed.slots.items():
                feed.line(lane, line(sample(slot)))
            self.assertEqual([p['speed'] for p in live()['players']], [10, 20, 30])
            now += 16
            feed.line(1, line(sample(1, 59)))
            self.assertEqual(live()['server']['sync_state'], 'save_only')
            feed.line(3, line(sample(2, 120)))
            self.assertEqual(live()['server']['sync_state'], 'pilot_live')
            feed.line(3, line(dict(sample(2, 180), sync_state='out_of_sync')))
            self.assertEqual(live()['server']['sync_state'], 'out_of_sync')

    def test_monitor_uses_game_slot_even_on_another_local_lane(self):
        docs = self.root / 'docs'
        log = docs / str(profile.PROFILES[0]) / 'x4ls-c3.log'
        log.parent.mkdir(parents=True)
        log.touch()
        proc = SimpleNamespace(pid=11, returncode=None, poll=lambda: proc.returncode)
        o = session.Options(clients=2, overlay=self.root, tick_hz=30, snapshot=self.save, play=True, focus=True,
                            alive_to=('127.0.0.1', 12345, '0'*32, {3: 2}))
        seen = []
        def step(_):
            url = f'http://127.0.0.1:{progress.map_port}/api/live.json'
            if not seen:
                self.assertEqual(get(url)['server']['sync_state'], 'save_only')
                seen.append(url)
                log.write_text(line(sample(2)))
                return
            self.assertEqual(seen, [url])
            end = time.monotonic() + 5
            while time.monotonic() < end:
                data = get(url)
                if data['server']['sync_state'] == 'pilot_live':
                    break
                time.sleep(0.05)
            self.assertEqual(data['players'][0]['slot'], 2)
            self.assertEqual(data['players'][0]['speed'], 20)
            proc.returncode = 0

        clock = SimpleNamespace(sleep=step, monotonic=time.monotonic, time=time.time, strftime=time.strftime)
        with (patch.object(profile, 'documents', lambda: docs), patch.object(session, 'time', clock),
              patch.object(session, 'alive_for', return_value=None)):
            session.monitor_play(o, self.root, None, [(3, profile.PROFILES[0], proc)], lambda text: None)
        self.assertTrue(seen)
        self.assertIsNone(progress.map_port)
        with self.assertRaises(OSError):
            get(seen[0])


if __name__ == '__main__':
    unittest.main()
