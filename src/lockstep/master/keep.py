"""The games a restart of the server does not end (docs/NETPLAY.md, "A restart of the server").

A game in direct mode runs on its host's own relay: the players do not notice that the server is away. Until 25 Dec the
server forgot every game when it stopped, and such a game went on without one: its heartbeats were answered 'no such
game', nobody could join it with its code any more, a public game was gone from the list, and its Resync got another
code. Now the server writes its games to one file as it stops (and every limits.keep_every_s, for a stop nobody
announced) and reads them as it starts, before the first request is answered.

What is written: the lobbies and the running games whose traffic does not pass this server, with their players and the
names of their files, which stay in the data folder meanwhile. A game on a relay of this server ends with it, because the
relay is a process of its own that holds the game's steps: it is written as ended, so that its players hear 'ended' as
before and its code waits for its Resync.

The file holds the secrets and the addresses of the games: it can be read by the service's user alone, and no line of a
log says more than how many games there were. It is one JSON document behind the SHA-256 of its bytes: a file that was cut
short or changed is no file. Nothing in here ends the server, and no game stands in another's way: each is a text of its
own in the document, so one that cannot be written or read is left out and counted, and the others are there."""
import dataclasses
import hashlib
import json
import os
from pathlib import Path
import re

from . import codes, files, games

NAME = 'games.json'
FORMAT = 1
STAMP_AHEAD = 1000   # a game's stamp is this much further at the start: every waiting poll is answered at once, also one of
                     # a player who had seen more than the file of a killed server holds
STORED_NAME = re.compile(r'[0-9a-f]{16}\.bin')   # files.receive's names of the session's files

# The fields that are not written as they are: what belongs to this process, what is counted again, and the times of
# this process's own clock (time.monotonic starts anew with the PC: they are written as ages).
GAME_NOT = {'changed', 'relay', 'starting', 'uploading', 'uploading_bytes', 'join_sizes', 'bytes_stored', 'players', 'files',
            'heartbeat', 'ended_at', 'vacated_slots', 'away'}
PLAYER_NOT = {'seen', 'step_at'}


def pack(value):
    """`value` as JSON can hold it. A tuple, a set and a dict (its keys are slots or names) say which they were."""
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, list):
        return [pack(one) for one in value]
    if isinstance(value, tuple):
        return {'tuple': [pack(one) for one in value]}
    if isinstance(value, (set, frozenset)):
        return {'set': [pack(one) for one in sorted(value)]}
    if isinstance(value, dict):
        return {'dict': [[pack(key), pack(one)] for key, one in value.items()]}
    raise TypeError(type(value).__name__)


def unpack(value):
    if isinstance(value, list):
        return [unpack(one) for one in value]
    if isinstance(value, dict):
        (kind, held), = value.items()
        if kind == 'tuple':
            return tuple(unpack(one) for one in held)
        if kind == 'set':
            return {unpack(one) for one in held}
        if kind == 'dict':
            return {unpack(key): unpack(one) for key, one in held}
        raise ValueError(kind)
    return value


def plain(one, without):
    return {field.name: pack(getattr(one, field.name)) for field in dataclasses.fields(one) if field.name not in without}


def goes_on(game):
    """Whether the game goes on without this server: a lobby, or a started game with no relay here."""
    return game.state != 'ended' and game.relay is None


def written(game):
    """Whether the game stands in the file: it goes on, or it ended and its code waits for its restart."""
    return goes_on(game) or (game.state == 'ended' and game.restarting)


def record(game, now):
    """One game for the file, as text. `now`: time.monotonic(). Whatever is wrong with the game raises."""
    players = [dict(plain(player, PLAYER_NOT), step_age=now - player.step_at) for player in game.players.values()]
    held = {'game': plain(game, GAME_NOT), 'players': players,
            'files': [[name, Path(one.path).name, one.size, one.sha256] for name, one in game.files.items()],
            'vacated': [[slot, now - at] for slot, at in game.vacated_slots.items()],
            'away': [[slot, pack(step), now - at] for slot, (step, at) in game.away.items()]}
    return json.dumps(held, separators=(',', ':'))


def members(all_games):
    """Who is in which game: when it changes, the file is written at the next second and not only every keep_every_s."""
    return {(game.game_id, game.state, tuple(sorted(player.ticket for player in game.players.values())))
            for game in all_games if written(game)}


def restore(text, now, lock_condition, games_dir):
    """The games.Game of one record; whatever is wrong with it raises. `lock_condition`: makes the game's condition."""
    row = json.loads(text)
    held = {key: unpack(value) for key, value in row['game'].items()}
    known = {field.name for field in dataclasses.fields(games.Game)} - GAME_NOT
    game = games.Game(**{key: value for key, value in held.items() if key in known}, heartbeat=now, changed=lock_condition())
    if not (games.GAME_ID.fullmatch(game.game_id) and games.SECRET.fullmatch(game.secret) and codes.normalize_code(game.code) == game.code
            and game.state in ('lobby', 'started', 'ended')):
        raise ValueError('game')
    if game.state == 'ended':
        game.ended_at = now
    game.stamp += STAMP_AHEAD
    known = {field.name for field in dataclasses.fields(games.Player)} - PLAYER_NOT
    for one in row['players']:
        player = games.Player(**{key: unpack(value) for key, value in one.items() if key in known}, seen=now)
        if not games.SECRET.fullmatch(player.ticket):
            raise ValueError('player')
        player.step_at = now - float(one['step_age'])
        game.players[player.slot] = player
    for name, stored, size, sha in row['files']:
        path = Path(games_dir) / game.game_id / 'files' / stored
        if name not in files.SESSION_FILES or not STORED_NAME.fullmatch(stored) or path.stat().st_size != size:
            raise ValueError('file')
        game.files[name] = games.StoredFile(path=path, size=size, sha256=sha)
    game.bytes_stored = sum(one.size for one in game.files.values())
    game.vacated_slots = {slot: now - float(age) for slot, age in row['vacated']}
    game.away = {slot: (unpack(step), now - float(age)) for slot, step, age in row['away']}
    return game


def probe_rows(probes, now):
    """The server's passed probes (Master.probes): a host probes its ports once, as it opens its lobby, so without them a
    lobby from before the restart would start over this server's relay, or not at all."""
    return [[ip, list(ports), pack(reached), now - at] for ip, of_ip in probes.items() for ports, (reached, at) in of_ip.items()]


def probes_back(rows, now, age):
    """Master.probes of the rows; one that cannot be read is left out. `age`: how long ago they were written."""
    probes = {}
    for row in rows if isinstance(rows, list) else ():
        try:
            ip, (udp_port, tcp_port), reached, at = row
            probes.setdefault(str(ip), {})[(int(udp_port), int(tcp_port))] = (unpack(reached), now - float(at) - age)
        except (TypeError, ValueError, KeyError):
            continue
    return probes


def write(folder, rows, wall, probes=()):
    """`rows` (record) and `probes` (probe_rows) into the file of `folder`, whole or not at all; readable by this user alone."""
    held = {'format': FORMAT, 'at': wall, 'games': rows, 'probes': list(probes)}
    body = json.dumps(held, separators=(',', ':')).encode('utf-8')
    part = Path(folder) / (NAME + '.part')
    part.unlink(missing_ok=True)
    out = os.open(part, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, 'O_BINARY', 0), 0o600)
    with os.fdopen(out, 'wb') as file:
        file.write(hashlib.sha256(body).hexdigest().encode('ascii') + b'\n' + body)
        file.flush()
        os.fsync(file.fileno())
    os.replace(part, Path(folder) / NAME)


def read(folder, wall, keep_s):
    """(records, probe rows, the seconds since they were written) of the file, or None: no file, not whole, of another format, or older
    than `keep_s`."""
    try:
        head, _, body = (Path(folder) / NAME).read_bytes().partition(b'\n')
        if hashlib.sha256(body).hexdigest().encode('ascii') != head:
            return None
        held = json.loads(body.decode('utf-8'))
        age = wall - held['at']
        if held['format'] != FORMAT or age > keep_s:
            return None
        return held['games'], held['probes'], max(0.0, age)
    except Exception:   # noqa: BLE001 - whatever is wrong with the file: it is no file
        return None
