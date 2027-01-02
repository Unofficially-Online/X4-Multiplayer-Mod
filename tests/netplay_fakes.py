"""Fakes for the netplay launcher tests: package 2's modules (masterclient, nat, netifs, landisco) and the master's
HTTP API v1, in memory and following docs/NETPLAY.md's interfaces ("Python interfaces between the packages"). Addresses
are documentation ranges (RFC 5737) and private LAN ranges; nothing here leaves this PC."""
import hashlib
import json
import os
import random
import secrets
import shutil
import socket
import sys
import tempfile
import threading
import time
import types
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import joinchoice, netkit, netplay  # noqa: E402
os.environ.setdefault(joinchoice.SWITCH, joinchoice.FAST)   # what these tests were written for; test_launcher_safe_join has the other

CODE_ALPHABET = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ'
RELAY_HOST = '203.0.113.50'     # the master's relay (relay mode)
HOST_PUBLIC = '198.51.100.20'   # the host's public address (direct mode)


def normalize_code(text):
    """The contract's normalize_code: 8 characters of the code alphabet, case and dash insensitive."""
    letters = str(text or '').strip().upper().replace('-', '')
    if len(letters) != 8 or any(ch not in CODE_ALPHABET for ch in letters):
        return None
    return letters[:4] + '-' + letters[4:]


class MasterError(Exception):
    def __init__(self, code, why='', status=0):
        super().__init__(why or code)
        self.code = code
        self.why = why or code
        self.status = status


class FakeMaster:
    """The master's state: games, files, players, the start. One per test; MasterClient objects talk to it."""

    def __init__(self, reachable=True, older=False, slots=True, save_cap=None, says_caps=True):
        self.reachable = reachable
        self.older = older   # a master before 7 Dec (no host_slot)
        self.slots = slots   # a master since 9 Dec: names in the lobby, POST .../slot (False: before it)
        self.host_move = True   # a master since 11 Dec (slotui-1): POST .../move, host_move in the lobby (False: before it)
        self.save_cap = save_cap     # session-save.xml.gz's cap in bytes (None: none in the fake)
        self.says_caps = says_caps   # a master since 11 Dec: the create answer's file_caps (False: before it)
        self.games = {}
        self.calls = []
        self.retakes = True   # a master since lobbyfix-3 (12 Dec): a launcher's join retakes the slot its earlier join holds
        self.retaken = []
        self.lost = {}   # {call: how many of its next answers never arrive}; the master did what was asked
        self.lock = threading.Lock()

    def module(self):
        master = self

        class Client:
            def __init__(self, base_url, timeout=10):
                self.base_url = base_url

            def __getattr__(self, name):
                method = getattr(master, 'api_' + name, None)
                if method is None:
                    raise AttributeError(name)

                def call(*args, **kwargs):
                    with master.lock:
                        master.calls.append((name, args, kwargs))
                    if not master.reachable and name != 'echo_address':
                        raise MasterError('unreachable', 'the master server does not answer')
                    answer = method(*args, **kwargs)
                    if master.lost.get(name, 0) > 0:
                        master.lost[name] -= 1
                        raise MasterError('unreachable', 'timed out')
                    return answer
                return call

        return types.SimpleNamespace(MasterClient=Client, MasterError=MasterError,
                                     master_url=lambda kit_dir=None, env=None: 'http://master.example.org:47100')

    def called(self, name):
        with self.lock:
            return [call for call in self.calls if call[0] == name]

    # the API
    lane_bytes = 1   # 0: a server that cannot bring a player of this version into a running game (0.29.1's files)

    def api_health(self):
        return {'version': 1, 'games': len(self.games), 'relays': 0, 'uptime_s': 1, **({'lane_bytes': 1} if self.lane_bytes else {})}

    def api_echo_address(self):
        return ('master.example.org', 47101)

    def api_create_game(self, name, public, release, players_max, session_sha256, open_slots=(), want='auto', direct=None, lan=None,
                        gamestart='', adaptive=False, pings=None, slot_keys=None, host_starts=False, host_slot=None,
                        host_name='', slot_names=None, new_slots=(), rejoin_slots=(), vlan=None):
        game_id = 'g' + secrets.token_hex(3)
        code = 'K7QX-3FNA' if not self.games else 'M8RT-5HJK'
        self.games[game_id] = {'game_id': game_id, 'name': name, 'public': public, 'release': release,
                               'players_max': players_max, 'session_sha256': session_sha256, 'want': want,
                               'direct': direct, 'lan': lan, 'code': code, 'secret': secrets.token_hex(16),
                               'host_ticket': secrets.token_hex(16), 'files': {}, 'state': 'lobby', 'stamp': 1,
                               'players': [{'slot': host_slot or 1, 'ready': True, 'host': True}], 'tickets': {}, 'start': None,
                               'slot_keys': {int(k): v for k, v in (slot_keys or {}).items()},
                               'open_slots': tuple(open_slots), 'send_join': [], 'gamestart': gamestart,
                               'adaptive': adaptive, 'pings': pings, 'host_starts': host_starts, 'away': [],
                               'vlan': vlan, 'rejoin_slots': tuple(rejoin_slots or ())}
        game = self.games[game_id]
        if self.slots:
            game.update(slot_names={str(k): v for k, v in (slot_names or {}).items()}, new_slots=list(new_slots or ()))
            if host_name:
                game['players'][0]['name'] = host_name
        if self.older and host_slot:   # a master before 7 Dec: slot_keys of slots 2..N, the host in slot 1, no host_slot
            if any(int(k) == 1 for k in (slot_keys or {})):
                del self.games[game_id]
                raise MasterError('bad_request', 'slot_keys: slots 2..3', 400)
            game['players'][0]['slot'] = 1
            return {'game_id': game_id, 'code': code, 'secret': game['secret'], 'host_ticket': game['host_ticket'], 'slot': 1}
        caps = {'file_caps': {'session-save.xml.gz': self.save_cap}} if self.save_cap and self.says_caps else {}
        return {'game_id': game_id, 'code': code, 'secret': game['secret'], 'host_ticket': game['host_ticket'],
                'slot': host_slot or 1, 'host_slot': host_slot or 1, **caps}

    def api_upload(self, game_id, secret, name, path):
        game = self.games[game_id]
        assert secret == game['secret'] or (name.startswith('j') and secret in game['tickets'])
        if name in game.get('refuse', ()):
            code = game.get('refuse_code', 'bad_name')
            raise MasterError(code, 'this master does not take ' + name, 409 if code == 'not_asked' else 400)
        if name == 'session-save.xml.gz' and self.save_cap and Path(path).stat().st_size > self.save_cap:
            raise MasterError('too_large', f'{name} may have at most {self.save_cap >> 20} MiB', 413)
        data = Path(path).read_bytes()
        game['files'][name] = data
        return {'name': name, 'size': len(data), 'sha256': hashlib.sha256(data).hexdigest()}

    def info(self, game):
        return {'game_id': game['game_id'], 'name': game['name'], 'release': game['release'], 'players': len(game['players']),
                'players_max': game['players_max'], 'state': game['state'], 'mode': 'direct' if game['direct'] else 'relay',
                'open_slots_free': len(self.free_slots(game)) if game['state'] != 'lobby' else 0, 'age_s': 1,
                **({'gamestart': game['gamestart']} if game.get('gamestart') else {})}

    @staticmethod
    def free_slots(game):
        """The master's rule: before the start the common load's slots first, then the open ones; after it the open ones."""
        opened = list(game.get('open_slots') or ())
        taken = {row['slot'] for row in game['players']}
        if game['state'] == 'lobby':
            order = [slot for slot in range(1, game['players_max'] + 1) if slot not in opened] + opened
        else:
            order = opened
        return [slot for slot in order if slot not in taken]

    def api_games(self, release):
        return [dict(self.info(game), compatible=game['release'] == release) for game in self.games.values() if game['public']]

    def api_code(self, code):
        for game in self.games.values():
            if game['code'] == code:
                answer = self.info(game)
                if game['lan']:   # the test's joiners share the host's public address
                    answer['lan'] = game['lan']
                return answer
        raise MasterError('unknown', 'no game has this code', 404)

    def api_join(self, game_id, release, code=None, name_key=None, name='', launcher='', beat_s=None, slot=None):
        game = self.games.get(game_id)
        if game is None:
            raise MasterError('unknown', 'no such game', 404)
        if release != game['release']:
            raise MasterError('incompatible', 'another release', 409)
        launchers = game.setdefault('launchers', {})   # ticket -> launcher id (a master since lobbyfix-3)
        if launcher and self.retakes and game['state'] == 'lobby':   # its own earlier join that died half-way: dropped
            for old, held in list(launchers.items()):
                if held == launcher and old in game['tickets']:
                    slot = game['tickets'].pop(old)
                    launchers.pop(old)
                    game['players'] = [row for row in game['players'] if row['host'] or row['slot'] != slot]
                    self.retaken.append(slot)
        free = self.free_slots(game)
        if not free:
            raise MasterError('full', 'the game is full', 409)
        keys = game.get('slot_keys', {})
        slot = next((k for k in free if name_key and keys.get(k) == name_key), None)
        if slot is None:   # a new player: a place no saved player's name holds first (add-player), not on an older master
            slot = next((k for k in free if keys and not keys.get(k) and not self.older), free[0])
        ticket = secrets.token_hex(16)
        game['tickets'][ticket] = slot
        if launcher:
            launchers[ticket] = launcher
        game['players'].append({'slot': slot, 'ready': False, 'host': False, **({'name': name} if name and self.slots else {})})
        game['stamp'] += 1
        files = {name: {'size': len(data), 'sha256': hashlib.sha256(data).hexdigest()} for name, data in game['files'].items()}
        if game.get('vlan'):   # the host's virtual-LAN addresses, to a ticket holder (The connection path, 16 Dec)
            return {'ticket': ticket, 'slot': slot, 'files': files, 'vlan': dict(game['vlan'])}
        return {'ticket': ticket, 'slot': slot, 'files': files}

    def api_download(self, game_id, ticket, name, dest, sha256, size, progress=None):
        game = self.games[game_id]
        assert ticket in game['tickets']
        data = game['files'][name]
        if hashlib.sha256(data).hexdigest() != sha256:
            raise MasterError('sha256', 'the download does not match')
        Path(dest).parent.mkdir(parents=True, exist_ok=True)
        half = len(data) // 2
        Path(dest).write_bytes(data)
        if progress:
            progress(half, len(data))
            progress(len(data), len(data))
        return Path(dest)

    def api_receiving(self, game_id, secret, name):
        return False

    def api_stands(self, game_id, ticket, name, path):
        assert ticket == self.games[game_id]['host_ticket']
        return self.games[game_id]['files'].get(name) == Path(path).read_bytes()

    def api_lobby(self, game_id, ticket, since=0, wait=25):
        time.sleep(0.02)
        game = self.games.get(game_id)
        if game is None:
            raise MasterError('unknown', 'no such game', 404)
        answer = {'stamp': game['stamp'], 'state': game['state'], 'players': [dict(row) for row in game['players']],
                  'start': game['start'], 'host_starts': game.get('host_starts', False)}
        taken = {row['slot'] for row in game['players']}
        away = [dict(entry) for entry in game.get('away') or [] if entry['slot'] not in taken]
        if away:
            answer['away'] = away
        if ticket == game['host_ticket'] and game.get('send_join'):   # the host is the saver of these joins
            answer['send_join'] = list(game['send_join'])
        if self.slots:
            answer['slot_choice'] = True
            if self.host_move:
                answer['host_move'] = True
            answer['slot'] = game['tickets'].get(ticket, game['players'][0]['slot'])
            if game.get('slot_names'):
                answer['slot_names'] = dict(game['slot_names'])
            if game.get('new_slots'):
                answer['new_slots'] = list(game['new_slots'])
        return answer

    def api_take_slot(self, game_id, ticket, slot):
        if not self.slots:
            raise MasterError('not_found', 'no such call', 404)
        game = self.games[game_id]
        old = game['tickets'][ticket]
        if game['state'] != 'lobby':
            raise MasterError('started', 'the game has started: the slots are fixed', 409)
        if slot != old and any(row['slot'] == slot for row in game['players']):
            raise MasterError('taken', f'slot {slot} is taken', 409)
        game['tickets'][ticket] = slot
        for row in game['players']:
            if row['slot'] == old and not row['host']:
                row['slot'] = slot
        game['stamp'] += 1
        return {'slot': slot}

    def api_move(self, game_id, secret, slot, to):
        if not (self.slots and self.host_move):
            raise MasterError('not_found', 'no such call', 404)
        game = self.games[game_id]
        if game['state'] != 'lobby':
            raise MasterError('started', 'the game has started: the slots are fixed', 409)
        rows = {row['slot']: row for row in game['players']}
        if slot not in rows or rows[slot]['host']:
            raise MasterError('not_found', 'no player in that slot', 404)
        if to in rows and rows[to]['host']:
            raise MasterError('host', 'the host plays the slot it hosted as', 409)
        moved = {slot: to, **({to: slot} if to in rows and to != slot else {})}
        for ticket, held in list(game['tickets'].items()):
            if held in moved:
                game['tickets'][ticket] = moved[held]
        for row in game['players']:
            if row['slot'] in moved:
                row['slot'] = moved[row['slot']]
        game['stamp'] += 1
        return {'moved': {str(a): b for a, b in moved.items()}}
    def api_ready(self, game_id, ticket, pings=None, page=False):
        game = self.games[game_id]
        slot = game['tickets'][ticket]
        for row in game['players']:
            if row['slot'] == slot:
                row['ready'] = True
                game.setdefault('pages', {})[slot] = page   # the ready's page (a launcher since 9 Dec)
        game['stamp'] += 1
        return {}

    def api_start(self, game_id, secret, stand_in=(), page=False, reached=(), open_slots=()):
        game = self.games[game_id]
        assert secret == game['secret']
        if open_slots:
            game['open_slots'] = tuple(sorted(set(game.get('open_slots') or ()) | set(open_slots)))
        game['stand_in'] = tuple(stand_in)
        game['host_page'] = page   # the host's page is up (a launcher since 9 Dec)
        game['reached'] = list(reached)
        keys = {hashlib.sha256(ticket.encode()).hexdigest()[:32] for ticket in game['tickets']}
        path = ''
        if game['direct']:
            relay = {'host': HOST_PUBLIC, 'port': game['direct']['udp_port'], 'token': secrets.token_hex(16)}
            mode = 'direct'
        elif game.get('vlan') and game['want'] == 'auto' and keys and keys <= set(reached):   # every joiner proved
            relay = {'host': HOST_PUBLIC, 'port': game['vlan']['udp_port'], 'token': secrets.token_hex(16)}
            mode, path = 'direct', 'vlan'
        else:
            relay = {'host': RELAY_HOST, 'port': 47200, 'token': secrets.token_hex(16), 'lane_bytes': True}   # as master/server.py
            if game['adaptive']:
                relay['adaptive'] = True   # the master's relay runs protocol 5 adaptive window (even with open slots)
            mode = 'relay'
        game['start'] = {'load_at': int(time.time()) + 30, 'relay': relay, 'mode': mode, **({'path': path} if path else {})}
        game['state'] = 'starting'
        game['stamp'] += 1
        return {}

    def api_heartbeat(self, game_id, auth, tick=0, state='lobby'):
        return {}

    def api_step(self, game_id, ticket, step):
        game = self.games[game_id]
        slot = game['tickets'][ticket]
        for row in game['players']:
            if row['slot'] == slot:
                row['step'] = dict(step, age_s=0)
        game['stamp'] += 1
        return {}

    def api_leave(self, game_id, ticket, step=None):
        game = self.games.get(game_id)
        if game and ticket in game['tickets']:
            slot = game['tickets'].pop(ticket)
            game['players'] = [row for row in game['players'] if row['slot'] != slot]
            if step and step.get('what') in ('restart', 'error'):
                game['away'].append({'slot': slot, 'step': dict(step, age_s=0)})
            game['stamp'] += 1
        return {}

    def api_delete(self, game_id, secret, over=False):
        self.games.pop(game_id, None)
        return {}

    def api_probe(self, udp_port, tcp_port, nonce):
        return {'tcp': True, 'ip': HOST_PUBLIC}

    # what another player does at the master (a joiner this test does not run as a flow)
    def add_player(self, game_id, ready=True):
        game = self.games[game_id]
        slot = self.free_slots(game)[0]
        game['players'].append({'slot': slot, 'ready': ready, 'host': False})
        game['stamp'] += 1
        return slot


class FakeMapping:
    def __init__(self, udp_port, tcp_port, method='upnp'):
        self.method = method
        self.external_ip = HOST_PUBLIC
        self.udp_port = udp_port
        self.tcp_port = tcp_port
        self.lease = 3600
        self.released = False

    def renew(self):
        return True

    def release(self):
        self.released = True


class FakeNat:
    def __init__(self, map_ok=True, reachable=True):
        self.map_ok = map_ok
        self.is_reachable = reachable
        self.mappings = []
        self.kept = []

    def map_ports(self, udp_port, tcp_port, lease=3600, timeout=3.0, log=None):
        if not self.map_ok:
            return None
        mapping = FakeMapping(udp_port, tcp_port)
        self.mappings.append(mapping)
        return mapping

    def keep_mapped(self, mapping, stop):
        self.kept.append((mapping, stop))
        thread = threading.Thread(target=stop.wait, daemon=True)
        thread.start()
        return thread

    def public_endpoint(self, host, echo_port=47101, timeout=2.0):
        return (HOST_PUBLIC, 50000, 38.4)

    def reachable(self, client, udp_port, tcp_port, timeout=4.0):
        return {'tcp': self.is_reachable, 'udp': self.is_reachable, 'ip': HOST_PUBLIC}

    normalize_code = staticmethod(normalize_code)


class FakeNetifs:
    def __init__(self, rows):
        self.rows = rows

    def addresses(self):
        return [dict(row) for row in self.rows]

    def best_for(self, peer_ip, candidates):
        prefix = '.'.join(str(peer_ip).split('.')[:3]) + '.'
        return sorted(candidates, key=lambda ip: 0 if ip.startswith(prefix) else 1)

    @staticmethod
    def virtual_addresses(entries):   # the real rule (The connection path): only rows of a virtual LAN count
        from lockstep.launcher import netifs
        return netifs.virtual_addresses(entries)

    @staticmethod
    def site_address(ip):
        from lockstep.launcher import netifs
        return netifs.site_address(ip)


class FakeAnnouncer:
    made = []

    def __init__(self, release, code, name, tcp_port, players, players_max, port=47102):
        self.fields = {'release': release, 'code': code, 'name': name, 'tcp_port': tcp_port, 'players': players,
                       'players_max': players_max}
        self.started = False
        self.stopped = False
        FakeAnnouncer.made.append(self)

    def update(self, players=None, code=None):
        if players is not None:
            self.fields['players'] = players

    def start(self):
        self.started = True

    def stop(self):
        self.stopped = True


class FakeLandisco:
    def __init__(self, found=()):
        self.found = list(found)
        self.Announcer = FakeAnnouncer

    def scan(self, seconds=2.5, port=47102):
        return [dict(entry) for entry in self.found]


def network(master=None, nat=None, netifs=None, landisco=None):
    return netplay.Network(masterclient=master.module() if master else None, nat=nat or FakeNat(),
                           netifs=netifs or FakeNetifs([{'ip': '192.168.10.5', 'netmask': '255.255.255.0',
                                                         'broadcast': '192.168.10.255', 'name': 'eth0'}]),
                           landisco=landisco or FakeLandisco())


# ---- sessions on disk ----
SAFE_SETS = ["native_gate_render_motion='interpolate'", 'native_gate_pilot_window={40,640}']


def recipe_for(players, save_sha, dll_sha, session=None, open_slots=()):
    return {'kind': 'x4ls-play-recipe', 'version': 1, 'role': 'session', 'players': players, 'mode': 'coop',
            'minutes': 4660.0, 'full_logs': False, 'lua_block': 'Pause,Unpause,SaveGame', 'set': list(SAFE_SETS),
            'open': list(open_slots),
            'join_mode': 'report', 'window': [40, 72040], 'gate_dll_sha': dll_sha, 'snapshot_sha': save_sha,
            'session': session, 'mixed_platform': False, 'save_every': 20.0}


def session_dict(players, save_sha, save_path):
    return {'format': 'x4ls-session-1', 'base_start': 'x4ep1_gamestart_discover', 'mode': 'coop', 'players': players,
            'snapshot': {'path': str(save_path), 'sha256': save_sha, 'bytes': 6}, 'player_ship': '0' * 16,
            'player_sector': 'cluster_14_sector001_macro', 'fixture': ['1' * 16] * 12, 'hulls': {}, 'slots': {}}


SETUP_MD = b'<mdscript name="Setup"/>\n'


def overlay_core(overlay, players, dll, md=SETUP_MD):
    """The files every built overlay has whatever its session (build_play_overlay.py from one kit gives them the same
    bytes on every PC): the gate DLL, an md file, the probe, the config, ui.xml.files (extension.verify_overlay needs the
    last two). The host's fakes and the joiner's fake build both write them, as the real builder does."""
    overlay = Path(overlay)
    for sub in ('md', 'ui', 'native'):
        (overlay / sub).mkdir(parents=True, exist_ok=True)
    (overlay / 'native' / 'x4lan_gate_64.dll').write_bytes(dll)
    (overlay / 'md' / 'setup.xml').write_bytes(md)
    (overlay / 'ui' / 'native_gate_probe.lua').write_text('-- the probe\n')
    (overlay / 'ui' / 'config.lua.append').write_text(f'X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@\n-- {players}\n')
    (overlay / 'ui.xml.files').write_text('ui/native_gate_probe.lua\n')


def make_session(folder, players=2, dll=b'MZ-gate', save=b'SAVE-1', open_slots=()):
    """A session as netkit.SessionFiles: an overlay folder with a valid recipe, the save, the gate DLL."""
    folder = Path(folder)
    overlay = folder / 'overlay'
    overlay_core(overlay, players, dll)
    save_path = folder / 'session-save.xml.gz'
    save_path.write_bytes(save)
    save_sha = hashlib.sha256(save).hexdigest()
    dll_sha = hashlib.sha256(dll).hexdigest()
    recipe = recipe_for(players, save_sha, dll_sha, session_dict(players, save_sha, save_path.resolve()), open_slots)
    (overlay / 'play-recipe.json').write_text(json.dumps(recipe, sort_keys=True))
    overlay_manifest(overlay)   # a built overlay has its manifest (the joiner's prepared-game check reads it)
    return netkit.SessionFiles(overlay=overlay, snapshot=save_path, recipe=recipe, players=players, sha256=save_sha)


def session_save(players, seed=276944566, tail=b''):
    """A session save as X4 writes one (gzip; the header names the start and the seed), small."""
    import gzip
    text = ('<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n<save name="fixture" date="1"/>\n'
            f'<game id="X4" version="900" build="611726" start="x4ep1_gamestart_discover" seed="{seed}"/>\n'
            f'<player name="Pilot {players}" money="5000"/>\n</info>\n</savegame>\n').encode() + tail
    return gzip.compress(text)


def overlay_manifest(overlay):
    overlay = Path(overlay)
    manifest = {p.relative_to(overlay).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                for p in sorted(overlay.rglob('*')) if p.is_file() and p.name != 'x4lane-manifest.json'}
    (overlay / 'x4lane-manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')


def host_session(kit_root, players=2, open_slots=(), seed=276944566, md=SETUP_MD,
                 work_path=None, extra=None, base_start=None, story=False, built=True):
    """A host session as x4ls new-session leaves it in a kit's sessions/ (netkit.cached_session takes it): session.json
    (no fixture), the save, spec.json, the overlay (an md file, the probe, the config, the gate DLL of the kit, the
    recipe, the manifest; extra: more overlay files, {relative path: bytes}), and the capture's and the base overlay's
    folders beside. work_path: the path session.json names (the work folder new-session wrote it in). base_start: its
    start (default the default start); story: every slot 2..N with its own copy of the start's story (new-session
    --story 2..N). built: marked as built by this kit's code (netkit.mark_built, as make_session does); False: as an
    older release's ready-made session (netkit.current_session builds its overlay again)."""
    kit = netkit.Kit(kit_root)
    base_start = base_start or netkit.HOST_SESSION_START
    key = netkit.host_session_key(kit, players, netkit.HOST_SESSION_MODE, base_start, open_slots)
    folder = kit.sessions / key
    overlay = folder / 'overlay'
    overlay_core(overlay, players, Path(kit.gate_dll).read_bytes(), md)
    save = session_save(players, seed)
    (folder / 'session-save.xml.gz').write_bytes(save)
    save_sha = hashlib.sha256(save).hexdigest()
    slots = {str(k): {'gamestart': base_start, 'story': None, 'plots': [{'id': 'story', 'copy': f'GS_Copy_P{k}'}]}
             for k in range(2, players + 1)} if story else {}
    hulls = {k: f'{0x100 + int(k):016x}' for k in slots}
    described = {'format': 'X4LAN_SESSION_1', 'base_start': base_start, 'mode': 'coop', 'players': players,
                 'fixture': [], 'fixture_form': 'none', 'seed': str(seed), 'hulls': hulls, 'slots': slots,
                 'snapshot': {'path': str(work_path or folder.resolve() / 'session-save.xml.gz'), 'sha256': save_sha,
                              'bytes': len(save)}}
    (folder / 'session.json').write_text(json.dumps(described, indent=1, sort_keys=True))
    (overlay / 'session.json').write_text(json.dumps(described, indent=1, sort_keys=True))
    (folder / 'spec.json').write_text(json.dumps({'format': 'X4LAN_SESSION_START_SPEC_1', 'players': players}))
    recipe = recipe_for(players, save_sha, netkit.sha256_file(kit.gate_dll), described, open_slots)
    (overlay / 'play-recipe.json').write_text(json.dumps(recipe, indent=1, sort_keys=True))
    for name, data in (extra or {}).items():
        (overlay / name).parent.mkdir(parents=True, exist_ok=True)
        (overlay / name).write_bytes(data)
    overlay_manifest(overlay)
    if built:
        netkit.mark_built(kit, folder)
    for left in ('capture-overlay', 'overlay.base'):   # what new-session leaves beside, not part of a shipped session
        (folder / left / 'ui').mkdir(parents=True)
        (folder / left / 'ui' / 'config.lua.append').write_text('X4LAN_CONFIG.test_profile = "45841"\n')
    return folder


def release_kit(folder, release='0123456789ab-ba9876543210', dll=b'MZ-gate'):
    folder = Path(folder)
    (folder / 'native').mkdir(parents=True)
    (folder / 'native' / 'x4lan_gate_64.dll').write_bytes(dll)
    (folder / 'release.json').write_text(json.dumps({'release': release, 'commit': '0' * 40,
                                                     'gate_dll_sha256': hashlib.sha256(dll).hexdigest(), 'built': 'now'}))
    return folder


def fake_build(calls):
    """build_overlay's runner: records the command and writes the overlay build_play_overlay.py would (its recipe with
    this kit's gate DLL)."""
    def run(command, cwd=None, capture_output=True, text=True, encoding=None, errors=None):
        calls.append(command)
        out = Path(command[command.index('--out') + 1])
        dll = Path(command[command.index('--gate-dll') + 1])
        save = Path(command[command.index('--snapshot') + 1])
        players = int(command[command.index('--players') + 1])
        opened = [int(slot) for slot in command[command.index('--open') + 1].split(',')] if '--open' in command else []
        out.mkdir(parents=True)
        # as build_play_overlay.py: the same bytes from the same recipe (the gate DLL in native/, the recipe, the manifest)
        session = json.loads(Path(command[command.index('--session') + 1]).read_text()) if '--session' in command else None
        named = command[command.index('--snapshot-sha') + 1] if '--snapshot-sha' in command else netkit.sha256_file(save)
        recipe = recipe_for(players, named, netkit.sha256_file(dll), session, open_slots=opened)
        if '--rejoin' in command and command[command.index('--rejoin') + 1]:   # a join game (a slot is a slot)
            recipe['rejoin'] = [int(slot) for slot in command[command.index('--rejoin') + 1].split(',')]
        overlay_core(out, players, dll.read_bytes())
        (out / 'play-recipe.json').write_text(json.dumps(recipe, sort_keys=True))
        overlay_manifest(out)
        return types.SimpleNamespace(returncode=0, stdout='play overlay: ' + str(out), stderr='')
    return run


# hoststarts.load's (rows, refused) of the stock game as this PC's X4 9.00 has it (Discover, the Terran cadet start).
STARTS = ([{'id': 'x4ep1_gamestart_discover', 'label': 'The Untested Explorer', 'story': False, 'page': 1021, 'line': 400},
           {'id': 'x4ep1_gamestart_terran1', 'label': 'Terran Cadet', 'story': True, 'page': 1021, 'line': 900}],
          {'x4ep1_gamestart_trade': 'start x4ep1_gamestart_trade: the snapshot capture needs the player in a ship in open '
                                    'space (on_foot)'})


class FakeBackend(netplay.Backend):
    """The flow's backend without X4: the clipboard in memory, sessions from files, installs recorded."""

    def __init__(self, work, host_files=None, own=None, starts=None):
        self.work = Path(work)
        self.clipboard = ''
        self.host_files = host_files
        self.own = own
        self.starts = starts      # host_starts' (rows, refused): the Host form's starts; None: no table
        self.installed = []
        self.hosted = []
        self.hosted_starts = []   # (base_start, story) of each host_session
        self.hosted_modes = []    # the mode of each host_session ('' the launcher's default)
        self.page = False         # page_up's answer: False as a launcher that cannot tell (the long wait)
        self.page_waits = []      # the wait_s of each page_up

    def clipboard_get(self):
        return self.clipboard

    def clipboard_set(self, text):
        self.clipboard = text
        return True

    def host_starts(self, mode):
        return self.starts

    def host_session(self, players, progress, cancelled, open_slots=(), base_start='', story=None, mode=''):
        self.hosted.append((players, tuple(open_slots)) if open_slots else players)
        self.hosted_starts.append((base_start, story))
        self.hosted_modes.append(mode)
        progress(0.5)
        progress(1.0)
        return self.host_files

    def install_session(self, files, progress, check=None):
        if check is not None:   # as the lobby's backend: a cancelled job changes nothing of X4 (lobbyfix-1)
            check()
        self.installed.append(files)
        progress(1.0)

    def kit_session(self):
        return self.own

    def page_up(self, wait_s, check=None):
        self.page_waits.append(wait_s)
        return self.page

    def work_folder(self):
        self.work.mkdir(parents=True, exist_ok=True)
        return self.work

    def save_folder(self):
        return self.work / 'profile-save'


def free_port_pair():
    """A UDP and TCP port P, free on this PC (a host's relay, file service and lobby all share P)."""
    for _ in range(200):
        port = random.randrange(20000, 60000)
        try:
            with socket.socket() as tcp, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp:
                tcp.bind(('0.0.0.0', port))
                udp.bind(('0.0.0.0', port))
            return port
        except OSError:
            continue
    raise RuntimeError('no free port pair')


def wait_for(predicate, seconds=10):
    return netplay.wait_until(predicate, seconds)


class Folder:
    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name)

    def cleanup(self):
        # A problem report a flow's thread still writes (Flow.auto_report after an error) holds its zip open a moment:
        # tried again for a few seconds, then left to the system's temp folder.
        for _ in range(20):
            shutil.rmtree(self.path, ignore_errors=True)
            if not self.path.exists():
                break
            time.sleep(0.25)
        try:
            self.tmp.cleanup()
        except OSError:
            pass


def round_begins(o, kept=None):
    """The real start of a lobby round (netlobby.run_once) with these options, up to the server's address: no X4, no kit."""
    from lockstep.launcher import netlobby

    class Enough(Exception):
        pass
    with mock.patch.object(netlobby.netkit, 'Kit', return_value=mock.Mock(**{'own_session.return_value': None})), \
            mock.patch.object(netlobby.game, 'install_of', return_value=Path('X4')), \
            mock.patch.object(netlobby.game, 'verify_exe'), mock.patch.object(netlobby.game, 'lanes_root', return_value=Path('lanes')), \
            mock.patch.object(netlobby.steam, 'status', return_value=(True, '')), \
            mock.patch.object(netlobby.lobby, 'free_lane', return_value=1), \
            mock.patch.object(netlobby.lobby, 'lane_in_use', return_value=False), \
            mock.patch.object(netlobby, 'master_url', side_effect=Enough):
        try:
            netlobby.run_once(o, lambda text: None, kept=kept)
        except Enough:
            return o
    raise AssertionError('the round went on without the server')
