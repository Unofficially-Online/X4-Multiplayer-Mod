"""Why nothing of the relay reached this PC's X4: what a report must show about it.

31 Dec 2026: a player's X4 loaded seven times and stopped at step 0 each time, five times on the host's own network and twice
over Cloudflare, because no packet of the relay ever came (the gate's why=relay_silent). The reports could not say whether the
line, the relay or a program on that PC threw the packets away: the launcher's web calls and the server's echo got through.

So the launcher asks the relay on X4's own way, from a socket of its own, every ASK_EVERY_S while its X4 loads:

    NGASK|5|<token>|<slot>|<nonce>|....    (padded: the answer is never longer than the question)
    NGSAID|5|<token>|<slot>|<nonce>|1      1: the relay has X4's reports of that slot, 0: not one yet

and stops asking once the relay has heard X4. Answers and a 0 to the end: this PC's packets go there and back, X4's own do
not leave it (a firewall or a security program that names X4.exe). The same questions, longer and quicker, show once how much this
PC's line carries up (linetest.py). No answer at all: nothing of this PC gets there, nothing
comes back, or the relay throws it away: one of an older release does, and a host's own to an address nobody named. row() is written once, only when X4 stopped without a single packet:
numbers and kinds, never a name, a path or an address (docs/PRIVACY.md, section 4). Windows is only read."""
import collections
import ntpath
import os
import re
import secrets
import select
import socket
import threading
import time

from . import linetest, netifs

ASK_EVERY_S = 5.0
ASK_BYTES = 96
ASKS_MAX = 180            # a quarter of an hour, the longest load there is: a relay that never answers is asked no longer
LOOK_S = 0.25
SILENT = re.compile(r'NATIVE_GATE ADAPTIVE_STOP .*\bpings=0\b.*\bresends=(\d+)\b.*\bwhy=relay_silent\b')
SAID = re.compile(rb'NGSAID\|5\|([0-9A-Za-z]+)\|(\d{1,2})\|(\d{1,10})\|([01])')
POLICY = r'SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy'
PROFILES = (('private', 'StandardProfile'), ('public', 'PublicProfile'), ('domain', 'DomainProfile'))
WIRELESS = re.compile(r'wi-?fi|wireless|wlan|802\.11')
TUNNEL = re.compile(r'tunnel|vpn|(?:^|[\W_])t(?:ap|un)(?:$|[\W_\d])')
VIRTUAL = re.compile(r'virtual|hyper-v|vethernet|vmware|docker')


def question(token, slot, nonce, size=ASK_BYTES):
    return f'NGASK|5|{token}|{slot}|{nonce}|'.encode('ascii').ljust(size, b'.')


class Wire:
    """What linetest.measure asks with: an Asker's socket, for one slot."""

    def __init__(self, asker, slot):
        self.asker, self.slot, self.clock = asker, slot, asker.clock
        self.number = secrets.randbelow(1 << 30)

    def ask(self, size):
        self.number += 1
        try:
            self.asker.sock.sendto(question(self.asker.token, self.slot, self.number, size), self.asker.address)
        except OSError:   # as one that is lost on the way
            pass
        return self.number

    def come(self, until):
        out = []
        if select.select([self.asker.sock], [], [], max(0.0, until - self.clock()))[0]:
            for _ in range(64):
                try:
                    found = SAID.fullmatch(self.asker.sock.recv(2048))
                except ConnectionResetError:
                    continue
                except BlockingIOError:
                    break
                if found and found.group(1).decode('ascii') == self.asker.token and int(found.group(2)) == self.slot:
                    out.append((int(found.group(3)), self.clock(), found.group(4) == b'1'))
        return out


class Asker:
    """slots: {k: slot} of this PC's clients; live(k): its X4 runs and its gate has not stopped; line(linetest.Result): hears once
    how much this PC's line carries up (None: nobody wants to know)."""

    def __init__(self, host, port, token, slots, live, every=ASK_EVERY_S, clock=time.monotonic, line=None):
        self.address, self.token, self.slots, self.live, self.every, self.clock = (host, int(port)), token, dict(slots), live, every, clock
        self.asked, self.answers, self.best_ms, self.heard = ({k: 0 for k in slots} for _ in range(4))
        self.refused = 0           # Windows says so when the relay's PC answers that nobody listens on the port
        self.unsent = 0            # questions this PC itself did not let out: a line that changes, a program that forbids it
        self.sent = {}             # nonce -> (k, clock)
        self.line, self.began = line, clock()
        self.sock, self.done = None, threading.Event()
        self.thread = threading.Thread(target=self.run, name='x4ls-relay-ask', daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.done.set()
        if self.thread.is_alive():
            self.thread.join(timeout=2)

    def ask(self):
        """One question for every client whose X4 the relay has not heard; False when there is nobody to ask for any more."""
        left = False
        for k, slot in self.slots.items():
            if self.heard[k] or self.asked[k] >= ASKS_MAX:
                continue
            left = True
            if not self.live(k):
                continue
            nonce = secrets.randbelow(1 << 31) + 1
            self.sent[nonce] = (k, self.clock())
            if len(self.sent) > 64:
                del self.sent[next(iter(self.sent))]
            self.asked[k] += 1
            try:
                self.sock.sendto(question(self.token, slot, nonce), self.address)
            except OSError:   # the next one may get out
                self.unsent += 1
        return left

    def take(self, data):
        found = SAID.fullmatch(data)
        if not found or found.group(1).decode('ascii') != self.token:
            return
        k, at = self.sent.pop(int(found.group(3)), (None, 0.0))
        if k is None or int(found.group(2)) != self.slots[k]:
            return
        ms = max(1, round(1000 * (self.clock() - at)))
        self.answers[k] += 1
        self.best_ms[k] = min(self.best_ms[k] or ms, ms)
        self.heard[k] = int(found.group(4))

    def test_line(self):
        """Once, while X4 loads: the relay answers, and has no report of X4's yet."""
        k, slot = next(iter(self.slots.items()))
        if self.line is None or self.heard[k] or not self.answers[k] or self.clock() < self.began + (slot - 1) * linetest.APART_S:
            return
        hears, self.line = self.line, None
        try:
            hears(linetest.measure(Wire(self, slot), self.done.is_set))
        except Exception:   # noqa: BLE001 - no number, then: the place counts as any other
            pass

    def run(self):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as self.sock:
                self.sock.bind(('', 0))
                self.sock.setblocking(False)
                while not self.done.is_set() and self.ask():
                    until = self.clock() + self.every
                    while not self.done.is_set() and self.clock() < until:
                        self.test_line()
                        if not select.select([self.sock], [], [], LOOK_S)[0]:
                            continue
                        try:
                            self.take(self.sock.recv(2048))
                        except ConnectionResetError:
                            self.refused += 1
        except Exception:   # noqa: BLE001 - it only helps a report: never the session's end
            pass

    def row(self, k, sent):
        """What is known behind a stop without a single packet of the relay (SILENT; sent: its number)."""
        if self.answers.get(k):
            said = (f'{self.answers[k]} answers (best {self.best_ms[k]} ms), the relay had '
                    + ("heard X4: its answers do not reach X4" if self.heard[k] else "not heard X4: X4's packets do not leave this PC, or are lost on the way"))
        else:
            said = ('no answer (none comes from a relay before 0.29.8 either, nor from one that does not know this address)'
                    + (f', {self.refused} times nobody listened there' if self.refused else ''))
        if self.unsent:
            said += f'; {self.unsent} questions did not get out of this PC'
        return (f'client {k}: no packet of the relay ever reached X4, which sent {sent}. This launcher asked the relay on the same way '
                f'{self.asked.get(k, 0)} times: {said}. ' + surroundings(self.address))


def line_hears(o, log):
    """What the test of this PC's line comes to: a row of the log, and the number to o.line_hook. None: nobody wants it."""
    hook = getattr(o, 'line_hook', None)
    if hook is None:
        return None

    def hears(result):
        log(linetest.row(result))
        if result.kbit is not None:
            hook(result.kbit)
    return hears


def asker_for(o, live, log=lambda text: None):
    """The Asker of o.alive_to's clients (session.Alive's), started; None on the relay's own PC, and where the way to the relay begins
    with a program of ours on this PC (launcher/turn.py), which is there for X4 alone. X4LS_LINE_TEST=1, a test's: this PC's line is
    measured there as well, for games whose players and the narrow line between them are all on one PC."""
    to, line = getattr(o, 'alive_to', None), line_hears(o, log)
    if not to or str(to[0]).startswith('127.') and not (line and os.environ.get('X4LS_LINE_TEST') == '1'):
        return None
    host, port, token, slots = to
    return Asker(host, port, token, slots, live, line=line).start()


def adapter(entry):
    """What kind of adapter an addresses() entry is: one of four words, never its name or its maker's."""
    if netifs.virtual_kind(entry):
        return 'VPN'
    words = ' '.join(str(entry.get(key) or '') for key in ('name', 'description')).lower()
    for pattern, kind in ((WIRELESS, 'wireless'), (TUNNEL, 'VPN'), (VIRTUAL, 'virtual')):
        if pattern.search(words):
            return kind
    return 'cable'


def way_to(address):
    """This PC's own address on the way to `address` (nothing is sent), or None."""
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
            sock.connect(address)
            return sock.getsockname()[0]
    except OSError:
        return None


def firewall_values():
    """(the texts of Windows Firewall's rules, the profiles that block what goes out by default). Read only, no rights needed."""
    import winreg
    rules, blocked = [], []
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, POLICY + r'\FirewallRules') as key:
        for i in range(winreg.QueryInfoKey(key)[1]):
            rules.append(str(winreg.EnumValue(key, i)[1]))
    for name, profile in PROFILES:
        try:
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, POLICY + '\\' + profile) as key:
                if winreg.QueryValueEx(key, 'DefaultOutboundAction')[0] == 1:
                    blocked.append(name)
        except OSError:   # not set: allowed
            pass
    return rules, blocked


def firewall(rules, blocked, program='x4.exe'):
    """The live rules that name the program, counted."""
    count = {(action, way): 0 for action in ('block', 'allow') for way in ('in', 'out')}
    for text in rules:
        fields = dict(part.split('=', 1) for part in text.split('|') if '=' in part)
        key = (fields.get('Action', '').lower(), fields.get('Dir', '').lower())
        if key in count and fields.get('Active', '').upper() == 'TRUE' and ntpath.basename(fields.get('App', '')).lower() == program:
            count[key] += 1
    return (f"Windows Firewall's rules for X4.exe: block {count['block', 'in']} in, {count['block', 'out']} out; "
            f"allow {count['allow', 'in']} in, {count['allow', 'out']} out"
            + (f'; what goes out is blocked by default ({", ".join(blocked)})' if blocked else ''))


def surroundings(address):
    out = []
    try:
        entries = netifs.addresses()
        own = way_to(address)
        way = next((adapter(entry) for entry in entries if entry['ip'] == own), 'not known')
        kinds = collections.Counter(adapter(entry) for entry in entries)
        out.append(f'The way there: {way}; adapters up: {", ".join(f"{n} {kind}" for kind, n in sorted(kinds.items())) or "none"}.')
    except Exception as error:   # noqa: BLE001 - a row with less in it
        out.append(f'The adapters were not read ({type(error).__name__}).')
    if os.name == 'nt':
        try:
            out.append(firewall(*firewall_values()) + '.')
        except Exception as error:   # noqa: BLE001
            out.append(f"Windows Firewall's rules were not read ({type(error).__name__}).")
    return ' '.join(out)


def tell(asker, k, line, log):
    """Behind the gate's row of a stop without a single packet: the row of the log, from a thread of its own."""
    found = SILENT.search(line)
    if asker is None or not found:
        return None
    thread = threading.Thread(target=lambda: log(asker.row(k, found.group(1))), name='x4ls-relay-row', daemon=True)
    thread.start()
    return thread
