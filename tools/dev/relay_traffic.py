"""Read a single relay.log offline. Output UDP payload rates per interval and slot as JSON.

python tools/dev/relay_traffic.py RUN/relay.log

TRAFFIC is cumulative since startup, including intentionally dropped datagrams. The first interval
includes loading. Later intervals use differences. A reconnect can reassign an address's entire
history. Keep totals but omit per-slot estimates if any counter decreases or the unassigned '-'
bucket grows enough to absorb a previous peer. Logs cannot reveal every reassignment, including
a swap between occupied slots. The first interval uses the slot assignment at its end.
No addresses or payloads are printed.
"""
import argparse
import json
from pathlib import Path
import re

ROW = re.compile(r'NATIVE_GATE RELAY TRAFFIC tick=(\d+) s=(\d+(?:\.\d+)?) ((?:(?:\d+|-)=\d+/\d+/\d+/\d+ )*)at=')
EMPTY = (0, 0, 0, 0)


def rates(delta, seconds, ticks):
    inbound, received, outbound, sent = delta
    return dict(in_packets=inbound, out_packets=outbound, in_bytes=received, out_bytes=sent,
                in_bytes_per_s=round(received / seconds, 1) if seconds else None,
                out_bytes_per_s=round(sent / seconds, 1) if seconds else None,
                out_bytes_per_step=round(sent / ticks, 1) if ticks else None)


def intervals(lines):
    last_tick, last_s, before = 0, 0.0, {}
    for line in lines:
        match = ROW.search(line)
        if not match:
            continue
        tick, elapsed = int(match[1]), float(match[2])
        current = {}
        for pair in match[3].split():
            slot, values = pair.split('=')
            if slot in current:
                raise ValueError('duplicate slot in TRAFFIC row')
            current[slot] = tuple(map(int, values.split('/')))
        ticks, seconds = tick - last_tick, round(elapsed - last_s, 1)
        if not ticks and not seconds and current == before:
            continue
        diff = {s: tuple(a-b for a, b in zip(current.get(s, EMPTY), before.get(s, EMPTY)))
                for s in sorted(current.keys() | before.keys())}
        total = tuple(map(sum, zip(*diff.values()))) if diff else EMPTY
        if seconds < 0 or ticks < 0 or min(total) < 0:
            raise ValueError('TRAFFIC counters restarted, supply one relay session at a time')
        # A replacement's totals may already exceed the old address's. Small unassigned
        # heartbeats alone cannot account for all of that address's previous history.
        unassigned = diff.get('-', EMPTY)
        absorbed = any(slot != '-' and any(row) and all(a >= b for a, b in zip(unassigned, row))
                       for slot, row in before.items())
        uncertain = absorbed or any(min(row) < 0 for row in diff.values())
        yield dict(from_tick=last_tick, tick=tick, seconds=seconds, total=rates(total, seconds, ticks),
                   attribution_uncertain=uncertain,
                   slots=None if uncertain else {s: rates(row, seconds, ticks) for s, row in diff.items()})
        before, last_tick, last_s = current, tick, elapsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    args = parser.parse_args()
    with args.log.open(encoding='utf-8', errors='replace') as lines:
        result = list(intervals(lines))
    if not result:
        parser.error('no TRAFFIC samples found')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
