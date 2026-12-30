"""Who of a game's players is not in this session at all: a place of the save nobody sits in as the session begins.

The owner, 30 December: a save of four started by two said in the chat that players 3 and 4 had dropped out. The relay keeps an
empty place and a player who fell out in one list, each out from some step on, and the chat read that list alone. The launcher
knows who sits in the lobby as the game starts. It writes the empty places into its own session config (KEY), the chat says
nothing of them (native_gate_chat.lua, M.not_here), and the progress window does not list them. Once a friend has come in for
such a place, it is a place like any other.

Over a Resync: whoever was in the game as it ended and is not back is named, as somebody who went. Whoever was out by then was
named then and is not here now. Count keeps this by the rows of this PC's X4.
"""
import re

KEY = 'native_gate_not_here'
# The relay's list, a bit for each slot, when it changes. Before a session runs and behind its end the row says 'active=nil dropped=0'.
OUT = re.compile(r'NATIVE_GATE SESSION_WATCH slot=\S+ active=1 dropped=(\d+)')
LEFT = re.compile(r'NATIVE_GATE JOIN_ABORT tick=\d+ k=(\d+) reason=dropped')   # a place that stays open while the game runs
CAME = re.compile(r'NATIVE_GATE JOIN_HANDOVER tick=\d+ k=(\d+) ')


def numbers(slots):
    return {int(k) for k in slots or () if str(k).isdigit()}


def slots(start, before=None):
    """The places nobody sits in as this session begins, sorted. before: what the round before a Resync kept (Count): who was
    in it as it ended and is not back is not among them. The host knows the empty places from his own start; a friend has the
    lobby's players alone (start.here), and says nothing without them. Not the page's list of players: 'The game starts:
    reaching the host...' has taken that away by now, and player 2 was told that 3 and 4 had dropped out (four-two2-0297nh)."""
    own, host = int(start.slot), int(getattr(start, 'host_slot', 1) or 1)
    there = numbers(getattr(start, 'here', ()))
    if own == host:
        away = set().union(*(numbers(getattr(start, part, ())) for part in ('stand_in', 'gone_at_start', 'open_slots')))
    else:
        away = set(range(1, int(start.clients) + 1)) if there else set()
    return sorted(away - there - {own, host} - numbers((before or {}).get('here')))


def config_line(away):
    """The session config's line; none when everybody is here."""
    return f"X4LAN_CONFIG.{KEY} = {{{', '.join(map(str, away))}}}\n" if away else ''


def listed(names):
    """'Ana', 'Ana and Kim', 'Ana, Kim and player 4'."""
    names = list(names)
    return ' and '.join([', '.join(names[:-1]), names[-1]] if len(names) > 1 else names)


class Count:
    """Who is in this session now, kept in `info` (the session's rejoin info) for the round after a Resync: 'here', and
    'not_here' for its progress window."""

    def __init__(self, info, clients, start_without):
        self.info, self.everybody = info, set(range(1, int(clients) + 1))
        self.away, self.out = set(start_without), set()
        self.keep()

    def keep(self):
        gone = self.away | self.out
        self.info.update(here=sorted(self.everybody - gone), not_here=sorted(gone))

    def client_line(self, _k, line):
        if 'NATIVE_GATE ' not in line:
            return
        out, left, came = OUT.search(line), LEFT.search(line), CAME.search(line)
        if out:
            self.out = {k for k in self.everybody if int(out.group(1)) >> (k - 1) & 1}
        elif left:
            self.away.add(int(left.group(1)))
        elif came:
            self.away.discard(int(came.group(1)))
        else:
            return
        self.keep()
