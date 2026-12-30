"""One optional, loopback-only map for one running session. No HTTP work on the simulation thread."""
from __future__ import annotations

from contextlib import contextmanager
import http.client
import json
from pathlib import Path
import secrets
import threading
import time

from .extractor import _finite_number, _keep_local_observation, _merge_pilot_reports, _pilot_report, _read_json_safe
from .server import WebMapOptions, create_server

MARKER = '[X4LAN] WEBMAP_PAYLOAD '
CONTACTS = Path(__file__).resolve().parents[3] / '.local' / 'webmap'


class PilotFeed:
    """Only keep the latest complete observation from each local client of this session."""
    def __init__(self, slots, plan=None):
        self.slots = slots
        self.latest = {}
        self.lock = threading.Lock()
        # One browser view per launcher. Never switch companies if the first local client goes quiet.
        self.viewer = slots[min(slots)] if slots else None
        plan = plan or {}
        self.mode = plan.get('mode') if plan.get('mode') in ('coop', 'factions') else None
        rows = plan.get('slots')
        rows = rows if isinstance(rows, list) and all(isinstance(s, dict) for s in rows) else []
        self.companies = {k: row['faction'] for k, row in enumerate(rows, 1)
                          if isinstance(row.get('faction'), str) and row['faction']}
        self.company = self.companies.get(self.viewer)
        # Initial ownership can change when X4 applies the plan. A future pilot's ship may still be an NPC.
        self.foreign_ships = {row['ship'] for k, row in enumerate(rows, 1) if isinstance(row.get('ship'), str)
                              and (not self.company or self.companies.get(k) != self.company)}
        # Relations name the first slot in each company, not necessarily either pilot's slot.
        heads = {}
        for slot, faction in self.companies.items():
            heads.setdefault(faction, slot)
        self.head = heads.get(self.company)
        # A missing or ambiguous pair grants nothing.
        self.allowed = set()
        relations = plan.get('relations')
        if self.head and isinstance(relations, list):
            for faction, other in heads.items():
                a, b = sorted((self.head, other))
                rules = [r.get('relation') for r in relations if isinstance(r, dict)
                         and r.get('a') == a and r.get('b') == b]
                if len(rules) == 1 and rules[0] in ('allied', 'neutral'):
                    self.allowed.add(faction)

    def saved_ship(self, owner, slot, ship_id):
        """Return the viewer's company slot, the original NPC slot (None), or zero to omit a ship."""
        if self.foreign_ships and ship_id.removeprefix('[0x').removesuffix(']').zfill(16) in self.foreign_ships:
            return 0
        if slot is None:
            return None
        if self.mode == 'coop':
            return slot if owner == 'player' else 0
        if self.mode == 'factions' and owner == self.company:
            return self.head
        return 0

    def _visible(self, data, row):
        if row['slot'] == self.viewer:
            return True
        faction = self.companies.get(row['slot'])
        if self.mode != 'factions' or not self.company or not faction or row.get('faction') != faction:
            return False
        if faction == self.company:
            return True
        # Older probes sent all pilots. A start relation alone cannot authorize their live positions.
        return (faction in self.allowed and data.get('company_filter') is True
                and data['sync_state'] == 'in_sync')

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
        mode = data.get('mode')
        if mode not in ('coop', 'factions') or (self.mode and mode != self.mode):
            return
        if mode == 'factions':
            if data['source_slot'] != self.viewer:
                return
            # A second lane must never reinsert an omitted pilot through the co-op report merger.
            data['players'] = [row for row in data['players'] if self._visible(data, row)]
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
def offer(snapshot, slots, log, progress, folder=CONTACTS, *, overlay=None):
    """Never let an unavailable map prevent the game from running or swallow a game exception."""
    httpd = worker = marker = None
    stopped = threading.Event()

    def remove_contact():
        if marker:
            try:
                if marker.read_text('ascii') == httpd.session_map:
                    marker.unlink()
            except (OSError, ValueError):
                pass

    try:
        try:
            plan = _read_json_safe(Path(overlay) / 'player-identity-plan.json') if overlay else None
            feed = PilotFeed(slots, plan)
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
