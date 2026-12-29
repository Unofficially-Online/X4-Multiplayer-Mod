"""The host's network set-up kept for a resync's next round (resync-net, 18 Dec 2026).

A resync continues the same session with the same players on the same PC, a minute or two later. The round before
already mapped the game's ports on the router, had the master probe them and measured the pings; redoing all of it
cost the players' g9 resync about 58 s (a PCP search that times out, an SSDP search, SOAP calls, the probe, the
UDP echoes, every request at the internet's round trip). So the round that ends parks its set-up here (the mapping
stays renewed), and the next round of a resync takes it after one cheap check (the mapping renewed once on the
router; nothing to check when the first start found no gateway: the search is not repeated). Nobody takes it within
PARK_S: the mapping is released as it was before, at the game's end. netplay.resync_net switches it off."""

import atexit
import threading
import time

PARK_S = 300.0   # a resync's rounds are 1..3 minutes apart (a restart of X4 included); after this the mapping goes
PROBE_FRESH_S = 3000.0   # the server believes a passed probe for an hour (master/limits.py probe_valid_s): older than this,
#                          the next round probes again, with ten minutes left for the players to come back to its lobby

_LOCK = threading.Lock()
_KEPT = {}   # (udp_port, tcp_port) -> Kept


class Kept:
    """One round's network set-up: its mapping (None: no gateway answered, or none was asked), the event that stops
    its renewal, the master's probe answer, the echo (public IP known, ping ms), the site pings, the firewall verdict."""

    def __init__(self, ports, mapping, stop, release, reach=None, echo=None, pings=None, firewall=None,
                 clock=time.monotonic):
        self.ports = tuple(ports)
        self.mapping = mapping
        self.stop = stop
        self.release = release
        self.reach = dict(reach or {})
        self.echo = echo
        self.line = None        # whether the line changes its address (Flow.line_changes)
        self.pings = pings
        self.firewall = firewall
        self.at = clock()
        self.probed = self.at   # when the server's probe answered: park() moves `at`, never this
        self.forgotten = False  # the server has forgotten the game (it was started again), so its passed probe too
        self.clock = clock
        self.timer = None
        self.dropped = False

    def check(self):
        """The one cheap check: the mapping renewed once on the router (its external ports unchanged); True with no
        mapping (nothing was found at the first start: not searched again)."""
        if self.mapping is None:
            return True
        try:
            return bool(self.mapping.renew())
        except OSError:
            return False

    def probe_old(self):
        """The server reached this PC, but so long ago that it would not believe it any more at the next start (it would
        send a direct game over its own relay), or it was started again since. A PC it did not reach stays as it is:
        nothing to lose."""
        return bool(self.reach.get('tcp') and self.reach.get('udp')) and (self.forgotten or self.clock() - self.probed > PROBE_FRESH_S)

    def drop(self):
        """The renewal stopped and the mapping released (as at a game's end before resync-net)."""
        if self.dropped:
            return
        self.dropped = True
        if self.timer is not None:
            self.timer.cancel()
        if self.stop is not None:
            self.stop.set()
        if self.mapping is not None and callable(self.release):
            self.release(self.mapping)


def park(entry, log=print, park_s=PARK_S, timer=None, clock=time.monotonic):
    """Keeps entry for the next round for park_s seconds from now (its mapping still renewed); then it is dropped. The
    age counts from the park, not from the set-up (rn2, 18 Dec: a set-up reused by one resync was parked again and the
    next resync, 7 minutes after the first start, found it 'too old' and redid it)."""
    timer = timer or threading.Timer
    entry.at = clock()
    with _LOCK:
        old = _KEPT.pop(entry.ports, None)
        _KEPT[entry.ports] = entry
    if old is not None and old is not entry:
        old.drop()

    def expire():
        with _LOCK:
            if _KEPT.get(entry.ports) is not entry:
                return
            _KEPT.pop(entry.ports)
        entry.drop()
        log(f'resync net: the kept network set-up released (no resync within {park_s:g} s)')
    entry.timer = timer(park_s, expire)
    entry.timer.daemon = True
    entry.timer.start()


def peek(ports, park_s=PARK_S, clock=time.monotonic):
    """The kept set-up of these ports (still kept for take()), or None if absent or expired."""
    with _LOCK:
        entry = _KEPT.get(tuple(ports))
    if entry is None or entry.dropped:
        return None
    if clock() - entry.at > park_s:
        return None
    return entry


def take(ports, park_s=PARK_S, clock=time.monotonic):
    """The kept set-up of these ports (it is no longer kept: the caller adopts or drops it), or None."""
    with _LOCK:
        entry = _KEPT.pop(tuple(ports), None)
    if entry is None:
        return None
    if entry.timer is not None:
        entry.timer.cancel()
    if clock() - entry.at > park_s:
        entry.drop()
        return None
    return entry


def drop_all():
    """Every kept set-up released (the launcher ends)."""
    with _LOCK:
        entries = list(_KEPT.values())
        _KEPT.clear()
    for entry in entries:
        try:
            entry.drop()
        except Exception:   # noqa: BLE001 - a router that does not answer at exit changes nothing
            pass


atexit.register(drop_all)
