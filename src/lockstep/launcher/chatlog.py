"""The chat of a session in its run folder: chat.log, written while the session runs (x4ls play and every session form
that runs through session.monitor_play: netplay hosts and joiners, drop-in joins, the release check's runs).

The probe logs each chat line every client applies (tools/dev/native_gate_chat_core.lua: CHAT and CHAT_EVENT rows, the
same lines at the same tick on every client; a CHAT_EVENT of kind died is a player's death line) and each system line of one client (CHAT_LOCAL: a player left or dropped,
the session's end, a notice). chat.log takes every applied line once, in the order the clients' logs give them, and a
client's own lines with its number. The rows' fields are percent-encoded UTF-8 (no space inside a field)."""
import re
import time
from pathlib import Path
from urllib.parse import unquote

ROW = re.compile(r'NATIVE_GATE (CHAT|CHAT_EVENT|CHAT_LOCAL) (.*)$')
FIELD = re.compile(r'([a-z]+)=(\S*)')


def text(value):
    return unquote(value or '', encoding='utf-8', errors='replace')


def describe(row, fields):
    """(key, line) of one row: key None for a client's own line (never merged), or the line's identity across clients."""
    if row == 'CHAT_LOCAL':
        return None, text(fields.get('text'))
    tick, slot = fields.get('tick', '?'), fields.get('slot', '?')
    name, said, kind = text(fields.get('name')), text(fields.get('text')), fields.get('kind', 'say')
    if row == 'CHAT_EVENT' and kind == 'died':   # a death line: the line as the first client wrote it (X4's names in its language)
        return (row, tick, slot, kind), f'tick {tick}  {said} (player {slot})'
    if row == 'CHAT_EVENT':
        return (row, tick, slot, kind), f'tick {tick}  {name} (player {slot}) joined the game.'
    if kind == 'me':
        line = f'tick {tick}  * {name} (player {slot}) {said}'
    elif kind == 'name':
        line = f'tick {tick}  {text(fields.get("old")) or said} (player {slot}) is now called {name}.'
    elif kind == 'respawn':
        line = f'tick {tick}  {name} (player {slot}) respawned.'
    else:
        line = f'tick {tick}  {name} (player {slot}): {said}'
    return (row, tick, slot, kind, name, said), line


class ChatLog:
    """chat.log of one run folder; line(client, row) for every line a client's log gains."""

    def __init__(self, run_dir, clock=None):
        self.path = Path(run_dir) / 'chat.log'
        self.clock = clock or (lambda: time.strftime('%Y-%m-%d %H:%M:%S'))
        self.seen = set()
        self.lines = 0

    def line(self, client, row_text):
        m = ROW.search(row_text)
        if not m:
            return None
        row = m.group(1)
        fields = dict(FIELD.findall(m.group(2)))
        key, out = describe(row, fields)
        if key is not None:
            if key in self.seen:
                return None
            self.seen.add(key)
        else:
            kind = fields.get('kind', 'notice')
            out = f'[client {client}, {kind}] {out}'
        out = f'{self.clock()}  {out}'
        try:
            with self.path.open('a', encoding='utf-8') as f:
                f.write(out + '\n')
        except OSError:   # a full disk costs the row, never the game
            return out
        self.lines += 1
        return out
