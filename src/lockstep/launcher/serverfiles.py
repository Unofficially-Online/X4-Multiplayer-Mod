"""What a server that runs for days leaves on its disk (serverkeep.ServerKeep; docs/NETPLAY.md "Headless server").

X4's log grows by about 1.7 KB a step and the relay's input journal by 0.7: some 13 GB a day at 60 steps a second. A server
goes through its common loads with the same X4, whose one log every round copied from its beginning, and nobody cleared
older rounds or autosaves: the Multiplayer page does that, and a server has none (30 Dec).

- **A round's log is that round's** (copy_log): the head of X4's log, by which a reader knows the PC, and what came behind the
  round before.
- **Only the newest rounds keep their large files** (tidy), and beside them the newest that went wrong (its X4 was gone, or a
  player fell out of step: somebody will want to read why). Of the saves the game made by itself stay the newest, one an
  hour for a day and one a day for a week (twelve joins in an hour make twelve saves), and the one the running round goes on
  from. A save a player asked for, a milestone and every small file (launcher.log, relay.log, summary.json) stay.

Only folders of rounds this server ran itself are looked at (the list in its record), never another game of this PC."""
import json
import os
from pathlib import Path
import shutil
import time

RUNS_FULL = 3        # rounds whose logs and journals stay, the running one included
FAULTY_FULL = 3      # and of the rounds before them the newest that went wrong
FAULT = 'server-fault.txt'
SAVES_KEPT = 12      # saves a game made by itself (an autosave each 20 minutes, one at each common load), of each game,
OLDER = ((3600, 86400), (86400, 7 * 86400))   # and the newest of each hour of the last day, of each day of the last week
HEAD = 64 << 10      # of X4's log in front of a later round's part
LARGE = ('client*/engine-output.log', 'native-inputs.jsonl', 'native-barrier.json')


class LogParts:
    """How far the rounds before copied this X4's log."""

    def __init__(self):
        self.pid, self.path, self.upto = None, None, 0

    def began(self, path, pid):
        if (str(path or ''), pid) != (self.path, self.pid):   # another X4 writes its log anew
            self.path, self.pid, self.upto = str(path or ''), pid, 0

    def copy_log(self, source, target):
        """shutil.copy2 for a log of which the rounds before have a part already."""
        source, target = Path(source), Path(target)
        start = self.upto if str(source) == self.path else 0
        size = source.stat().st_size
        if start <= HEAD or size < start:
            shutil.copy2(source, target)
        else:
            with open(source, 'rb') as log, open(target, 'wb') as out:
                head = log.read(HEAD)
                head = head[:head.rfind(b'\n') + 1]
                out.write(head + b'[X4LAN] %d bytes are left out here: the rounds before have them\n' % (start - len(head)))
                log.seek(start)
                shutil.copyfileobj(log, out, 1 << 20)
            shutil.copystat(source, target)
        if str(source) == self.path:
            self.upto = size
        return target


def note_fault(run, why):
    """This round went wrong: its logs stay longer (tidy)."""
    try:
        with open(Path(run) / FAULT, 'a', encoding='utf-8') as f:
            f.write(f'{why}\n')
    except OSError:
        pass   # its logs go with the others then


def faulty(run):
    """The keeper noted a fault (its X4 was gone, the games parted: ServerKeep.note_split), or this PC's own relay found somebody
    out of step (desyncs.log: over the lobby server's relay it stays empty)."""
    try:
        return (Path(run) / FAULT).is_file() or (Path(run) / 'desyncs.log').stat().st_size > 0
    except OSError:
        return False


def sidecars(run):
    return [*Path(run).glob('saves/*.json'), *Path(run).glob('saves/*/*.json')]


def own_saves(run):
    """[(game, time, save, sidecar)] of a round's saves that nobody asked for."""
    from .savedgames import AUTO_SAVES
    found = []
    for sidecar in sidecars(run):
        try:
            data = json.loads(sidecar.read_text(encoding='utf-8'))
            if not isinstance(data, dict) or not (data.get('kind') == 'periodic' or
                                                  data.get('kind') == 'player' and data.get('save_file') in AUTO_SAVES):
                continue
            save = sidecar.with_name(Path(str(data.get('file') or '-')).name)
            found.append((str((data.get('game') or {}).get('id') or ''), save.stat().st_mtime, save, sidecar))
        except (OSError, ValueError, AttributeError):
            continue
    return found


def saves_to_go(found, now):
    """Those of one game's own saves (own_saves) that no rule keeps, newest first."""
    found = sorted(found, key=lambda s: s[1], reverse=True)
    kept, taken = {str(s[2]) for s in found[:SAVES_KEPT]}, set()
    for _game, at, save, _sidecar in found:
        for each, until in OLDER:
            if now - at < until and (each, int(at // each)) not in taken:
                taken.add((each, int(at // each)))
                kept.add(str(save))
    return [s for s in found if str(s[2]) not in kept]


def size_of(path):
    try:
        return path.stat().st_size
    except OSError:
        return 0


def tidy(runs, log=print, spare=(), now=None):
    """runs: the folders of this server's rounds, oldest first, the running one last. spare: saves that stay (the one the
    running round goes on from). Returns the folders that still hold something for the next look."""
    now = time.time() if now is None else now
    runs = [Path(r) for r in runs if Path(r).is_dir()]
    spare = {os.path.normcase(str(s)) for s in spare if s}
    gone = freed = 0
    before = runs[:-RUNS_FULL]
    wrong = [r for r in before if faulty(r)][-FAULTY_FULL:]
    old = [[p] for run in before if run not in wrong for name in LARGE for p in sorted(run.glob(name))]
    games = {}
    for found in (s for run in runs for s in own_saves(run)):
        games.setdefault(found[0], []).append(found)
    for found in games.values():
        old += [[save, sidecar] for _game, _at, save, sidecar in saves_to_go(found, now)
                if os.path.normcase(str(save)) not in spare]
    for files in old:
        for path in files:
            size = size_of(path)
            try:
                path.unlink()
            except OSError:
                break   # open in another program: at the next round, and a save's side file with it
            gone, freed = gone + 1, freed + size
    if gone:
        log(f'server: {gone} files of older rounds deleted, {freed / 1e6:.0f} MB (the newest {RUNS_FULL} rounds and the '
            f'newest {FAULTY_FULL} that went wrong keep their logs, the newest {SAVES_KEPT} saves of the game stay, '
            'and every save a player asked for)')
    last = {str(r) for r in runs[-RUNS_FULL:]}
    return [str(r) for r in runs if str(r) in last or sidecars(r) or any(p for name in LARGE for p in r.glob(name))]
