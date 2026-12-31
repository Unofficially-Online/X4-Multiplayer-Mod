"""The world files of a round's first unlike step stay on this PC (docs/NETPLAY.md "The first unlike step's world files").

X4 counts the whole world every so many steps and writes what changed since the count before into a world file (a census
record, x4lan-census-<k>.txt); it keeps the last eight. In a game that runs on for hours after its first unlike step the
file that names the unlike thing is long overwritten when the player presses Report. So the launcher, when it first hears
of an unlike step (Flow.trouble_desync, on every PC of the game), copies two of them into this round's game folder: the
last count before that step and the first one at or behind it (which X4 may write minutes later). A report takes a game
folder's world files anyway; these two go first and whole (report.collect).

Nothing runs while the game is in step. The wait ends with the round: a Resync in place keeps the same X4 open, whose
next world counts from step 1 again into the same eight files. A round keeps two pairs at most (a split that healed and
the real one behind it); every round has a game folder of its own, and a report takes the newest two.
"""
import os
import threading
from pathlib import Path

from . import report

FILE_MAX = 24 * 1024 * 1024       # a world file has at most 131,072 rows of 171 bytes (22 MB); about 1 to 8 MB in play
PAIRS = 2


class Keeper:
    """sources(): report.Sources of this round (None: no reports here); log(line); poll: seconds between looks; over: the
    event that is set when the round ends (Flow.session_over)."""

    def __init__(self, sources, log, poll, over):
        self.sources, self.log, self.poll, self.over = sources, log, poll, over
        self.lock = threading.Lock()
        self.steps = []

    def unlike(self, tick):
        """The game parted at step `tick`: its two world files are set aside as soon as they are written. Returns the
        thread that does it, or None (no game runs here, this parting is being kept already, or two are)."""
        sources = self.now()
        if self.over.is_set() or sources is None or not sources.census or sources.current is None:
            return None
        with self.lock:
            if tick in self.steps or len(self.steps) >= PAIRS:
                return None
            self.steps.append(tick)
        thread = threading.Thread(target=self.keep, args=(tick, Path(sources.current)), name='netplay-first-world', daemon=True)
        thread.start()
        return thread

    def now(self):
        try:
            return self.sources()
        except Exception as error:   # noqa: BLE001 - a copy for a report never disturbs the game
            self.log(f'netplay: the world files cannot be found: {type(error).__name__}: {error}')
            return None

    def keep(self, tick, run):
        """Both files, looking every `poll` seconds until the one at or behind the step is there. The round's end wakes it for
        one last look: the next world cannot have counted yet (it is not even loaded)."""
        done, last = set(), False
        while True:
            sources = self.now()
            if sources is None or not sources.census:   # X4 is closed: its own last files are in the game folder
                return
            for prefix, folder, since in sources.census:
                for found, path, _whole in report.pick_census(report.census_files(folder, since), tick, before=1, after=1):
                    if found not in done and self.copy(tick, found, path, run / prefix):
                        done.add(found)
            if last or any(found >= tick for found in done):
                return
            last = self.over.wait(self.poll)

    def copy(self, parted, tick, path, folder):
        """One world file as <folder>/x4lan-census-first-t<step>.txt, whole or not at all. True: dealt with."""
        target = folder / f'{report.FIRST_WORLD}{tick}.txt'
        part = target.with_suffix('.part')
        try:
            size = path.stat().st_size
            if size > FILE_MAX:
                self.log(f'netplay: the world file of step {tick} is too large to keep ({size >> 20} MB)')
                return True
            if target.is_file():           # another parting between the same two counts
                return True
            folder.mkdir(parents=True, exist_ok=True)
            part.write_bytes(path.read_bytes())
            if (report.census_record(part) or (None, False)) != (tick, True):   # X4 wrote it anew meanwhile
                part.unlink(missing_ok=True)
                return False
            os.replace(part, target)
        except OSError as error:
            self.log(f'netplay: the world file of step {tick} was not kept: {type(error).__name__}')
            return False
        self.log(f'netplay: the game parted at step {parted}: the world file of step {tick} is kept for a report '
                 f'({size / 1048576:.1f} MB)')
        return True
