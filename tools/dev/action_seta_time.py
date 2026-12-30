"""Reference time for the SETA action report, from the announced rate, never from the game time under test."""
import re
from pathlib import Path


def timeline(lines, last, *, relay=False):
    """[(first tick at the new rate, Hz)]. X4 arms the same rate in the menu and at load."""
    start = 'NATIVE_GATE RELAY TICK_DYNAMIC ' if relay else 'NATIVE_GATE TICK_RATE_ARMED '
    change = 'NATIVE_GATE RATE ' if relay else 'NATIVE_GATE TICK_RATE '
    initial = r'\bstart=(\d+)\b' if relay else r'\bhz=(\d+)\b'
    switch = (r'\bfrom=' if relay else r'\btick=') + r'(\d+) hz=(\d+)->(\d+)\b'
    result = []
    for line in lines:
        if start in line:
            m = re.search(initial, line.split(start, 1)[1])
            if not m or not 20 <= int(m[1]) <= 120 or (result and result != [(0, int(m[1]))]):
                raise ValueError('inconsistent initial tick rate')
            result = [(0, int(m[1]))]
        elif change in line:
            m = re.search(switch, line.split(change, 1)[1])
            if not m or not result:
                raise ValueError('missing or malformed tick rate')
            tick, before, after = map(int, m.groups())
            if tick <= result[-1][0] or before != result[-1][1] or not 20 <= after <= 120 or before == after:
                raise ValueError('invalid tick rate transition at %d' % tick)
            result.append((tick, after))
    return [(t, hz) for t, hz in result if t <= last]


def schedule(clients, players, run, last):
    rates = [timeline(clients[k].get('seta_rates', []), last) for k in players]
    if any(r != rates[0] for r in rates[1:]):
        raise ValueError('tick rates disagree between clients')
    if run and (Path(run)/'relay.log').is_file():
        with (Path(run)/'relay.log').open(encoding='utf-8', errors='replace') as lines:
            announced = timeline(lines, last, relay=True)
        if announced and announced != rates[0]:
            raise ValueError('client tick rates disagree with the relay')
    # Preserve the original fixed 30 Hz check for historical logs with no clock notices at all.
    return rates[0] or [(0, 30)]


def seconds(rates, begin, end):
    """Elapsed base time for (begin, end]. A switch at step S already changes game(S)-game(S-1)."""
    total = 0.0
    for start, hz in reversed(rates):
        if end <= begin:
            break
        if start <= end:
            first = max(begin+1, start)
            total += (end-first+1) / hz
            end = first-1
    return total
