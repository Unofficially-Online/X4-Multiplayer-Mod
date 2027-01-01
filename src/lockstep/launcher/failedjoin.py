"""A join that fails at a server where nobody sits (x4ls server): what a host would do by hand (main, 28 Dec 2026).

A friend comes into the running game by himself, and his game does not match the others': the relay ends his join. In a game with
a host somebody presses Resync then. At a server nobody does, and the friend tried the same way again and again.

- The first time he goes back to the waiting room by himself (netlobby.continued_look: the room of a server says that it is one)
  and comes in the safe way: one chat line, everybody saves and loads together (letin.Door, which keeps that from going on
  without end).
  Until AGAIN_S after the last such failure nobody else comes in the fast way either: this game's fast way has just failed.
- Does he fail once more within WITHIN_S, also behind that reload, he is told why and stays out for AGAIN_S. The others play on.
- One whose game parts later is sent back into the running game by himself, as in every game (rejoin.Watch.join_start). Only when
  that fails too it counts here; is his X4 still in the game then, it is told to leave (rejoin.Watch.join_ends).

- One who was put out of a round's lobby, for everybody stood and waited for him (HostJob.nobody_waits_for), counts here as well
  (held_up): out for AGAIN_S at once, and for OFTEN_S when that had happened within WITHIN_S before.

This is a way to join, not a Resync by itself: with a host at the page nothing of it runs."""
import time

WITHIN_S = 1800
AGAIN_S = 600
TRIES = 2
OFTEN_S = 1800
NO_NAME = 'no name'   # players without one: nobody can tell them apart, so they count as one
ONCE_S = 10   # two words of one failure: the relay's, and the end of the way back that began by itself


def clock_time(at):
    """'7:13 AM': the time as a player reads it."""
    return time.strftime('%I:%M %p', time.localtime(at)).lstrip('0')


def held_up(failed, key, now=None):
    """info['failed'] with one who held a whole round up (the time of his last failure may lie ahead: so long he stays out)."""
    now, key = time.time() if now is None else now, key or NO_NAME
    before = [at for at in (failed or {}).get(key) or () if now - at < WITHIN_S]
    at = now + (OFTEN_S - AGAIN_S if len(before) >= TRIES else 0)
    return {**(failed or {}), key: [*before, *[at] * TRIES]}


class Failures:
    """The failed joins of one server's game, kept over its rounds in info['failed'] ({name key: [their times]})."""

    def __init__(self, info, kept=None, *, clock=time.time, log=print):
        self.clock, self.log = clock, log
        self.failed = info['failed'] = {str(key): [float(at) for at in times] for key, times in (kept or {}).items()}
        self.keys = {}        # slot -> the name key of the player seen there last
        self.leaving = set()  # the slots whose join failed, until their players are gone: they go by themselves

    def look(self, rows, watch):
        """rows: [(slot, name key)] of the other players; watch: the session's rejoin.Watch (its failed_joins are taken)."""
        self.keys.update({slot: key or NO_NAME for slot, key in rows})
        self.leaving.intersection_update({slot for slot, _ in rows})
        if not self.keys:   # behind the Start the lobby is asked every 1.5 s: until its first answer nobody has a name
            return
        news = getattr(watch, 'failed_joins', None)
        while news:
            slot = news.pop(0)
            self.leaving.add(slot)
            self.note(self.keys.get(slot, NO_NAME), slot)

    def note(self, key, slot):
        times = self.failed.setdefault(key, [])
        if times and self.clock() - times[-1] < ONCE_S:
            return
        times[:] = [at for at in times if self.clock() - at < WITHIN_S] + [self.clock()]
        self.log(f"failed join: player {slot}'s game did not match the others': " + (
            f'not taken in again for {AGAIN_S // 60} minutes ({len(times)} times in {WITHIN_S // 60} minutes)' if len(times) >= TRIES
            else 'he comes in by the waiting room, with a reload for everybody'))

    def closed(self):
        """Whether nobody comes into the running game by himself."""
        return any(self.clock() - at < AGAIN_S for times in self.failed.values() for at in times)

    def out(self):
        """{name key: seconds} of those who are not taken in for so long."""
        left = {key: AGAIN_S - (self.clock() - times[-1]) for key, times in self.failed.items() if len(times) >= TRIES}
        return {key: seconds for key, seconds in left.items() if seconds > 0}
