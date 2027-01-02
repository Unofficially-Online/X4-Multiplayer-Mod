"""The lobby server that does not answer a host, and the code that then works at home only.

Without the lobby server a game has no short join code. The host's page gives a long one that names this PC's own address
(nethost.HostJob.host_lan), and behind a router that opens no port that address means nothing outside the host's home.
Nobody was told (1 Jan 2027: one answer that came too late, and a friend elsewhere got such codes while the server was up
all the time). Here:
- what went wrong with a question, by kind, for the log and in plain words for the page (Fault, fault_of), and which kinds
  are worth another question (ask_again);
- which addresses mean something in one home only (home_address);
- the page's row about the code and the line under the code (the state's code_note: text, home, hint, copied), always its
  first (with_note);
- the thread that goes on asking while such a lobby is open (ServerWatch), and the one that answers at the lobby's door
  while the game goes over to the server (Door).
"""
import errno
import http.client
import ipaddress
import random
import socket
import ssl
import threading
import time
from dataclasses import dataclass, replace

from . import netifs
from .modname import MOD_NAME

AGAIN_S = (20, 30)     # an open home lobby asks the server again so often
GO_OVER_PAUSES_S = (60, 180, 600)   # behind a game the server did not take: until the next try, the last one repeats
LOOKUP_QUICK_S = 3     # a name this PC failed to look up sooner than this is looked up once more (ask_again)
DOOR_EVERY_S = 0.2

# What the page says of each kind, in its brackets.
WORDS = {
    'name': 'its name was not found: is this PC online?',
    'offline': 'this PC has no way to the internet',
    'blocked': f'a firewall on this PC blocks {MOD_NAME}',
    'clock': "the secure connection was refused: is this PC's clock right?",
    'portal': 'something else answered: does this network ask you to sign in?',
    'busy': 'too many requests from your internet address',
    'refused': 'the connection was refused',
    'broken': 'the connection broke off',
    'silent': 'no answer in time',
    'error': 'it answered with an error',
}
OFFLINE_ERRNOS = {errno.ENETUNREACH, errno.EHOSTUNREACH, errno.ENETDOWN, errno.EADDRNOTAVAIL, 10049, 10050, 10051, 10065}
BLOCKED_ERRNOS = {errno.EACCES, errno.EPERM, 10013}
CLOCK_CODES = (9, 10)   # OpenSSL's verify codes: the certificate is not valid yet, or has ended


def causes(error):
    """The error and everything it was made from: urllib's reason, and what it was raised from."""
    found, left = [], [error]
    while left:
        one = left.pop(0)
        if isinstance(one, BaseException) and not any(one is other for other in found):
            found.append(one)
            left += [getattr(one, 'reason', None), one.__cause__]
    return found


def kind_of(error):
    """Which of WORDS a failed question to the lobby server is."""
    status = int(getattr(error, 'status', 0) or 0)
    if status == 429 or getattr(error, 'code', '') == 'rate_limited':
        return 'busy'
    if status == 408:
        return 'silent'
    if status:   # an answer that is a page, where ours is JSON: a hotel's or a guest Wi-Fi's sign-in
        return 'portal' if status < 400 or status == 511 else 'error'
    for one in causes(error):
        if isinstance(one, socket.gaierror):
            return 'name'
        if isinstance(one, TimeoutError):
            return 'silent'
        if isinstance(one, ssl.SSLError):
            if isinstance(one, ssl.SSLEOFError) or 'EOF' in str(one):
                return 'broken'
            return 'clock' if getattr(one, 'verify_code', 0) in CLOCK_CODES else 'portal'
        if isinstance(one, ConnectionRefusedError):
            return 'refused'
        if isinstance(one, (ConnectionError, http.client.HTTPException)):
            return 'broken'
        number = getattr(one, 'errno', None)
        if number in OFFLINE_ERRNOS:
            return 'offline'
        if number in BLOCKED_ERRNOS:
            return 'blocked'
    return 'silent'


@dataclass(frozen=True)
class Fault:
    """Why the lobby server's answer did not come: the kind, the error's own text, how often it was asked and for how long.
    refusal: the server did answer, and said this instead of taking the game."""
    kind: str
    raw: str = ''
    asked: int = 1
    seconds: float = 0.0
    refusal: str = ''

    @property
    def words(self):
        return WORDS.get(self.kind, WORDS['silent'])

    def row(self):
        """For the launcher's log."""
        return f'{self.kind}; asked {self.asked} time{"" if self.asked == 1 else "s"} in {self.seconds:.0f} s'


def fault_of(error, asked=1, seconds=0.0):
    return Fault(kind_of(error), str(getattr(error, 'why', '') or error)[:160], asked, seconds)


def not_taken(error, said):
    """The Fault of a game that did not get to the server. said: the master call's error behind `error`, or None."""
    if said is None:
        why = ' '.join(getattr(error, 'lines', ()) or (str(error),))
        return Fault('error', why[:160], refusal=why)
    status = int(getattr(said, 'status', 0) or 0)
    own = status >= 400 and status != 408 and not str(getattr(said, 'code', '')).startswith('http_')   # (http_: a proxy's page)
    fault = fault_of(said)
    return replace(fault, refusal=fault.raw) if own else fault


class Silent(str):
    """Flow.master's note when the server did not answer: the same text as ever, and why."""
    def __new__(cls, text, fault):
        note = super().__new__(cls, text)
        note.fault = fault
        return note


def fault_in(note):
    fault = getattr(note, 'fault', None)
    return fault if isinstance(fault, Fault) else Fault('silent')


def ask_again(error, asked, seconds):
    """Whether a host's first question is asked once more behind its `asked`-th, which failed after `seconds`. A PC that is
    not online must not wait for a server: one more try two seconds later, for a line that is just coming up, and none when
    the lookup itself took long. A certificate that does not pass, a sign-in page, a firewall or a refusal is the same the
    next time; too many requests were waited out already (Job.while_busy)."""
    kind = kind_of(error)
    if kind in ('name', 'offline'):
        return asked == 1 and seconds < LOOKUP_QUICK_S
    return kind in ('silent', 'refused', 'broken') or kind == 'error' and int(getattr(error, 'status', 0) or 0) >= 500


# ---- addresses ----
PROVIDER_NETWORK = ipaddress.IPv4Network('100.64.0.0/10')   # an internet provider's own; Tailscale's and NetBird's too


def home_address(ip, net):
    """Whether this address means something in one home only: a private one, or one of an internet provider's own, and not one
    of a virtual LAN this PC is on (its friends are on it too, wherever they live)."""
    address = netifs.parse_ipv4(ip)
    if address is not None and (address.is_loopback or address.is_link_local):   # (this PC is on no network at all)
        return True
    if address is None or not (netifs.site_address(ip) or address in PROVIDER_NETWORK):
        return False
    module = net.get('netifs')
    try:
        rows = module.addresses() if module is not None else ()
    except OSError:
        rows = ()
    for row in rows:
        own = netifs.parse_ipv4(row.get('ip'))
        if own is None or netifs.adapter_kind(row) is None:
            continue
        if address in PROVIDER_NETWORK and own in PROVIDER_NETWORK:   # (each PC has a network of its own there)
            return False
        prefix = netifs.netmask_prefix(row.get('netmask') or '255.255.255.255')
        if prefix is not None and prefix < 32 and address in ipaddress.IPv4Network(f'{own}/{prefix}', strict=False):
            return False
    return True


# ---- the page's row about the code (the state's code_note) ----
# {text, home, hint, copied}: the row above the code; home: the code is not for everybody, the row is a warning; hint: the line
# under the code (none: the page's own, 'is on your clipboard. Send it...'); copied: only of a code that works everywhere.
AWAY = 'the lobby server could not be reached ({why})'
NOT_TAKEN = 'the lobby server answers but did not take this game ({why})'
REFUSAL_MAX = 57   # of the server's own words: the row of a home code stays within the launcher's line (netplay.LINE_MAX_CHARS)
LINES = {          # by what the code is good for without the server
    'home': 'This code only works in your home network: {server}.',
    'shut': '{Server}. Windows Firewall may keep other players out.',          # the router let the port in, this PC does not
    'long': '{Server}. This long code works without it.',                      # ... and the PC does
    'other': '{Server}. This code works for players who can reach this PC.',   # an address the host set, or a virtual LAN's
}
AGAIN_LINE = 'The lobby server answers again. For a friend elsewhere, close this game and host it again.'
GOING_LINE = 'The lobby server answers again: making a code that works everywhere...'
BACK_LINE = 'The lobby server answers again: here is a code that works everywhere.'
HINTS = {'home': 'For players in your home network: press Copy.', 'shut': 'Press Allow below, then close this game and host it again.'}
WAITS = {'over': ' We keep trying: a code for friends elsewhere appears here by itself.',
         'tell': ' We keep asking and tell you here when the server answers.'}
GOING_HINT = 'Wait a moment: the new code appears here.'
COPY_HINT = 'Press Copy, then send the code to the other players.'


def server_words(fault):
    """What is the matter with the server, for a row."""
    return NOT_TAKEN.format(why=fault.refusal[:REFUSAL_MAX]) if fault.refusal else AWAY.format(why=fault.words)


def home_note(fault, where, waits=''):
    """The row of a game without the lobby server. where: which of LINES; waits: what the launcher goes on doing (WAITS): the
    game goes over by itself once the server takes it, or the page only says that it answers again."""
    server = server_words(fault)
    note = {'text': LINES[where].format(server=server, Server=server[0].upper() + server[1:]), 'home': where in HINTS}
    return dict(note, hint=HINTS[where] + WAITS.get(waits, '')) if note['home'] else note


def again_note(where):
    """The server answers again, and this game does not go there by itself (HostJob.note_of_code)."""
    return {'text': AGAIN_LINE, 'home': where in HINTS, **({'hint': HINTS['home']} if where == 'home' else {})}


def going_note():
    """While the game goes over: the lobby's page stays, its row says so."""
    return {'text': GOING_LINE, 'home': False, 'hint': GOING_HINT}


def back_note(copied):
    """The row once the server has the game. copied: its code is on the clipboard."""
    return {'text': BACK_LINE, 'home': False, 'copied': bool(copied), **({} if copied else {'hint': COPY_HINT})}


def with_note(game, lines):
    """The page's lines with the row about the code in front: the page has six, and the last ones are cut off."""
    note = game.get('code_note')
    if not note:
        return list(lines)
    if note.get('copied') is False:
        lines = [line.replace(' (on the clipboard)', '') for line in lines]
    return [note['text'], *lines]


# ---- while a home lobby is open ----
class ServerBack(Exception):
    """host_lan: the server answers again (client: who got the answer), and nobody has joined: the game goes there."""
    def __init__(self, client):
        super().__init__('the lobby server answers again')
        self.client = client


def first_ask_s(tries):
    """How long a home lobby waits before its first question: behind a game the server did not take longer each time."""
    return GO_OVER_PAUSES_S[min(tries, len(GO_OVER_PAUSES_S)) - 1] if tries else None


class ServerWatch:
    """Asks the lobby server again every AGAIN_S while the lobby is open, on a thread of its own: client is who got the last
    answer, None while there is none, and then fault says why (None before the first question).
    ask() -> (client, None) or (None, Fault)."""

    def __init__(self, ask, log, first_s=None):
        self.ask, self.log, self.first_s = ask, log, first_s
        self.client, self.fault, self.asked, self.said = None, None, 0, None
        self.began = time.monotonic()
        self.stopped = threading.Event()

    def start(self):
        threading.Thread(target=self.run, name='netplay-server-watch', daemon=True).start()
        return self

    def stop(self):
        if not self.stopped.is_set():
            self.stopped.set()
            if self.asked and self.client is None:
                self.log(f'netplay: the lobby server did not answer while this lobby was open ({self.row()})')

    def row(self):
        return f'asked {self.asked} more time{"" if self.asked == 1 else "s"} in {time.monotonic() - self.began:.0f} s'

    def run(self):
        wait = self.first_s or random.uniform(*AGAIN_S)
        while not self.stopped.wait(wait):
            wait = random.uniform(*AGAIN_S)
            self.asked += 1
            client, fault = self.ask()
            if self.stopped.is_set():
                return
            self.fault, self.client = fault, client
            now = 'answers' if fault is None else fault.kind
            if now == self.said:   # a row for each change, not for each question
                continue
            self.said = now
            self.log(f'netplay: the lobby server answers again ({self.row()})' if fault is None else
                     f'netplay: the lobby server still does not answer ({fault.kind}: {fault.raw}): asked again every '
                     f'{AGAIN_S[0]} to {AGAIN_S[1]} s')


class Door:
    """The lobby's door while its game goes over to the server, which takes seconds: whoever comes with the home code is told to
    ask again in a moment (netlan.MOVES) instead of hearing nothing."""

    def __init__(self, lobby_host, log):
        self.lobby_host, self.log = lobby_host, log
        self.stopped = threading.Event()
        self.thread = threading.Thread(target=self.run, name='netplay-home-door', daemon=True)

    def __enter__(self):
        self.lobby_host.moving = True
        self.thread.start()
        return self

    def __exit__(self, *_error):
        self.close()

    def close(self):
        """Nobody but the job's own thread is at the lobby from here on."""
        self.stopped.set()
        self.thread.join()
        self.lobby_host.moving = False

    def run(self):
        while not self.stopped.wait(DOOR_EVERY_S):
            try:
                self.lobby_host.poll()
            except Exception as error:   # noqa: BLE001 - the game goes on without the door
                self.log(f'netplay: the home lobby\'s door: {type(error).__name__}: {error}')
                return
