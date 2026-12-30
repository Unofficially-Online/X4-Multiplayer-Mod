"""One optional, loopback-only map for one running session. No HTTP work on the simulation thread."""
from __future__ import annotations

from contextlib import contextmanager
import http.client
import json
from pathlib import Path
import secrets
import threading
import time

from .extractor import _finite_number, _keep_local_observation, _merge_pilot_reports, _pilot_report
from .server import WebMapOptions, create_server

MARKER = '[X4LAN] WEBMAP_PAYLOAD '
CONTACTS = Path(__file__).resolve().parents[3] / '.local' / 'webmap'


class PilotFeed:
    """Only keep the latest complete observation from each local client of this session."""
    def __init__(self, slots):
        self.slots = slots
        self.latest = {}
        self.lock = threading.Lock()

    def line(self, lane, line):
        text = line.partition(MARKER)[2]
        if not text or len(text) > 65536 or lane not in self.slots:
            return
        try:
            data = json.loads(text)
        except (ValueError, RecursionError):
            return
        if (not isinstance(data, dict) or data.get('source_slot') != self.slots[lane] or not _pilot_report(data)
                or data.get('sync_state') not in ('in_sync', 'out_of_sync') or 'fleet' in data or 'player_ships' in data):
            return
        # Log input may be truncated or contain invalid coordinates. Keep the last good sample.
        seen = set()
        for row in data['players']:
            if not isinstance(row, dict) or type(row.get('slot')) is not int or row['slot'] < 1 or row['slot'] in seen:
                return
            if any(_finite_number(row.get(key, 0)) is None for key in ('x', 'z', 'yaw')):
                return
            seen.add(row['slot'])
        with self.lock:
            old = self.latest.get(lane)
            if not old or data['tick'] > old[0]:
                self.latest[lane] = (data['tick'], time.monotonic(), data)

    def read(self):
        with self.lock:
            now = time.monotonic()
            rows = [self.latest[k] for k in sorted(self.latest) if now - self.latest[k][1] <= 15]
        if not rows:
            return None
        # The merger may discard local-only fields, so always use a fresh object.
        primary = dict(rows[0][2])
        primary['players'] = [dict(p) for p in primary['players']]
        primary['live_age_s'] = round(now - rows[0][1], 1)
        _keep_local_observation(primary)
        for _, _, peer in rows[1:]:
            if peer.get('sync_state') == 'out_of_sync':
                primary['sync_state'] = 'out_of_sync'
            else:
                _merge_pilot_reports(primary, peer, prepared=True)
        if primary.get('sync_state') != 'out_of_sync':
            primary['sync_state'] = 'pilot_live'
        return primary


def open_current(folder=CONTACTS):
    """Only open a map identified by a running launcher, never an arbitrary URL read from a file."""
    found = []
    for path in folder.glob('*.port'):
        try:
            port = int(path.stem)
            if not 1024 <= port <= 65535:
                continue
            conn = http.client.HTTPConnection('127.0.0.1', port, timeout=1)
            try:
                conn.request('GET', '/health')
                resp = conn.getresponse()
                if resp.status == 200 and json.loads(resp.read(8192)).get('session_map') == path.read_text('ascii').strip():
                    found.append(f'http://127.0.0.1:{port}/')
            finally:
                conn.close()
        except (ValueError, OSError, AttributeError, http.client.HTTPException):
            continue
    if not found:
        raise SystemExit('No active map. Launch the game with --webmap and wait for the session to load.')
    for url in found:
        print(url, flush=True)
    if len(found) == 1:
        import webbrowser
        webbrowser.open(found[0])
    return 0


@contextmanager
def offer(snapshot, slots, log, progress, folder=CONTACTS):
    """Never let an unavailable map prevent the game from running or swallow a game exception."""
    httpd = worker = marker = None
    stopped = threading.Event()
    feed = PilotFeed(slots)

    def remove_contact():
        if marker:
            try:
                if marker.read_text('ascii') == httpd.session_map:
                    marker.unlink()
            except (OSError, ValueError):
                pass

    try:
        try:
            options = WebMapOptions(save=Path(snapshot) if snapshot else None, port=0, local_stop=True)
            httpd, store = create_server(options, lazy=True)
            store.pilot_feed = feed
            httpd.session_map = secrets.token_hex(12)
            port = httpd.server_port
            folder.mkdir(parents=True, exist_ok=True)
            marker = folder / f'{port}.port'
            marker.write_text(httpd.session_map, encoding='ascii')

            def serve():
                try:
                    httpd.serve_forever(poll_interval=0.1)
                finally:
                    stopped.set()
                    progress.map_port = None
                    httpd.server_close()
                    remove_contact()
                    store.stop()

            worker = threading.Thread(target=serve, name='x4-local-map', daemon=True)
            worker.start()
            progress.map_port = port
            log(f'Local universe map http://127.0.0.1:{port}/')
        except (OSError, ValueError, RuntimeError) as error:
            log(f'Local map unavailable ({error})')

        def observe(lane, line):
            if not stopped.is_set():
                feed.line(lane, line)

        yield observe if worker and worker.is_alive() else None
    finally:
        if worker and worker.is_alive():
            if not stopped.is_set():
                httpd.shutdown()
            worker.join(timeout=1)
        elif httpd:
            httpd.server_close()
        remove_contact()
