"""The page's one progress line during a Resync (the owner, 18 Dec: his resync looked stuck: 152 s with no change on the
page while the host saved and uploaded). While a resync runs (rejoin.RESYNC_T0: this PC heard of it), every wait of the
next round says the phase in plain words and the seconds since then, and says it again at least every TICK_S.

Phases this launcher knows by itself: a joiner, that the host's continued game is not open yet (the host saves and makes
it) and how many of the session files the master lists (the host sends them); the host, its own save, pack and upload
(the bytes sent are not reported by the master's upload call, so the line gives the size and the seconds) and the players
not back yet; every PC, its own load."""
import threading
import time

from . import joinwords

TICK_S = 2.0   # the line's seconds are written again this often during one long call (an upload); the page needs <= 5 s

HOST_SAVING = 'The host is saving the game'
HOST_MAKING = 'The host is making the continued game'
HOST_FAILED = 'The host could not open the continued game'
HOST_SENDING = 'The host is sending the game'
YOU_SENDING = 'Sending the game to the other players'
YOU_PACKING = 'Packing the game for the other players'
ON_ITS_WAY = 'The save is still on its way to the server'
LOADING = 'Your game is loading'
DOWNLOADING = 'Downloading the game from the master server'


def since(clock=None):
    """Whole seconds since this PC heard of the running resync, or None when no resync runs."""
    from . import rejoin
    t0 = rejoin.RESYNC_T0[0]
    if t0 is None:
        return None
    return max(0, int((clock or time.monotonic)() - t0))


def mb(size):
    """Bytes as whole MB for the line (at least 1 for a file that is there)."""
    size = int(size or 0)
    return max(1, (size + (1 << 19)) >> 20) if size > 0 else 0


def sending(done=None, total=None, files=None, of=None, host=True):
    """The upload's words: 'The host is sending the game: 12 of 19 MB' when the MB are known, else the files, else the
    phase alone."""
    head = HOST_SENDING if host else YOU_SENDING
    if total:
        return f'{head}: {mb(done) if done else 0} of {mb(total)} MB' if done is not None else f'{head} ({mb(total)} MB)'
    if of:
        return f'{head}: {int(files or 0)} of {int(of)} files there'
    return head


def waiting_for(missing):
    """'Waiting for 2 players' (missing: a count or the names)."""
    n = missing if isinstance(missing, int) else len(list(missing))
    return f'Waiting for {n} player{"s" if n != 1 else ""}'


def round_after(config):
    """True in the round a resync continues (the launcher's config.rejoin): only there the clock is this resync's (a
    resync that never reached its first step leaves RESYNC_T0 set until the next one)."""
    return isinstance(getattr(config, 'rejoin', None), dict)


def line(words, seconds=None, on=True):
    """The page's line: 'Resync: <words> (<n> s since the Resync).', for a friend who joins 'Hotjoin: <words> (<n> s so far).', or
    None when no resync runs (seconds None and none running) or on is False: the caller shows its own words then."""
    if not on:
        return None
    seconds = since() if seconds is None else seconds
    if seconds is None:
        return None
    return f'{joinwords.word()}: {words} ({int(seconds)} s {"so far" if joinwords.hot() else "since the Resync"}).'


def with_line(words, *lines, seconds=None, on=True):
    """lines with the resync's line first while a resync runs (and on), else lines as they are."""
    first = line(words, seconds, on)
    return (first, *lines) if first else lines


class Ticker:
    """Writes say(line(words)) every TICK_S on its own thread while one long call runs (with Ticker(...):), so the
    seconds go on during an upload. Nothing at all while no resync runs."""

    def __init__(self, say, words, every=TICK_S, on=True):
        self.say, self.words, self.every, self.on = say, words, every, on
        self.stop = threading.Event()
        self.thread = None

    def tick(self):
        text = line(self.words)
        if text:
            try:
                self.say(text)
            except Exception:   # noqa: BLE001 - the line is never worth the upload
                pass

    def run(self):
        while not self.stop.wait(self.every):
            self.tick()

    def __enter__(self):
        if self.on and since() is not None:
            self.tick()
            self.thread = threading.Thread(target=self.run, name='resync-line', daemon=True)
            self.thread.start()
        return self

    def __exit__(self, *exc):
        self.stop.set()
        if self.thread is not None:
            self.thread.join(timeout=self.every + 1)
        return False
