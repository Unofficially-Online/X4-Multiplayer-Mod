"""The list of mods with a known problem (knownmods.py), new between two versions of X4 Online: one text file from our own
release page on GitHub.

WHERE: the release entry with the fixed name mods-list of our repository, its one file known_mods.json (URL). It is marked as a
pre-release and its name is no version, so the question for a new version (updatecheck.py) passes it over.
WHEN: once when the launcher starts, in the background, ASK_EVERY_S after the last question at the earliest whatever came of that
one, TIME_S at most. Never while the question for a new version is off (X4MP_UPDATE_CHECK=0), never from an unversioned checkout.
WHAT GOES OUT: the request for that one address with the launcher's fixed name. The whole list comes, the same for everybody, and
is compared with the mods here on this PC.
WHAT COMES IN is not trusted: encrypted with a checked certificate or not at all, from GitHub's own addresses alone (a release's
file is handed over from one of theirs, HOSTS), BYTES_MAX at most, and then only what knownmods.read lets through: a malformed
list is no list, a malformed entry is left out. The higher number wins, so an older list never takes a newer one's place, and a
number from the days to come is refused, so no list can shut out the ones behind it. It is text for a line on the page: never
code, no part of a session, and nothing here turns a mod off or stops a join."""
import json
import os
from pathlib import Path
import ssl
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

from . import knownmods, updatecheck

URL = f'https://github.com/{updatecheck.REPO}/releases/download/mods-list/known_mods.json'
HOSTS = ('github.com', 'release-assets.githubusercontent.com', 'objects.githubusercontent.com')
HOPS = 2
ASK_EVERY_S = 86400.0
TIME_S = 4.0
KEPT_NAME = 'known-mods.json'
KEPT_BYTES_MAX = 2 * knownmods.BYTES_MAX + 200   # the list as one JSON string, and when it was asked for


def allowed(url):
    """True for an encrypted address of GitHub's own: no port, no name or password in it."""
    parts = urllib.parse.urlsplit(url if isinstance(url, str) else '')
    return parts.scheme == 'https' and parts.netloc in HOSTS


class Redirects(urllib.request.HTTPRedirectHandler):
    """GitHub answers with the address of the file's own place. Any other place is refused, unencrypted ones too."""
    max_redirections = HOPS

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not allowed(newurl):
            raise urllib.error.HTTPError(req.full_url, code, 'sent to another place', headers, fp)
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def opener(https=None):
    """What opens the address: https alone (nothing here can open http, ftp or a file), with the PC's proxy if it has one."""
    made = urllib.request.OpenerDirector()
    for handler in (urllib.request.ProxyHandler(), https or urllib.request.HTTPSHandler(context=ssl.create_default_context()),
                    urllib.request.HTTPErrorProcessor(), urllib.request.HTTPDefaultErrorHandler(), Redirects(),
                    urllib.request.UnknownHandler()):
        made.add_handler(handler)
    return made


def fetch(https=None, clock=time.monotonic):
    """The bytes behind URL. Raises for anything else: too long, too slow, another place, no such file, no network."""
    until = clock() + TIME_S
    request = urllib.request.Request(URL, headers={'User-Agent': updatecheck.USER_AGENT, 'Accept': 'application/octet-stream'})
    raw = b''
    with opener(https).open(request, timeout=TIME_S) as answer:
        while True:
            part = answer.read1(8192)   # what has come, at most: a sender that drips is cut off by the clock below
            raw += part
            if len(raw) > knownmods.BYTES_MAX:
                raise ValueError('the list is too long')
            if not part:
                return raw
            if clock() > until:
                raise TimeoutError('the list came too slowly')


class News:
    """This PC's newest list: the one of this version, or a newer one that came since. on_new(): called when one came."""

    def __init__(self, log, on_new=None, path=None, fetcher=fetch, environ=None, now=time.time):
        if path is None:
            from . import game
            path = game.LOCAL / 'x4ls' / KEPT_NAME
        self.log, self.on_new, self.path, self.fetcher = log, on_new, Path(path), fetcher
        self.environ, self.now = environ, now
        self.thread = None
        self.asked, self.kept = self.read_kept()

    def read_kept(self):
        """(when GitHub was last asked, the list that came then as text) from the file here, checked like new each time."""
        try:
            with open(self.path, 'rb') as file:
                data = json.loads(file.read(KEPT_BYTES_MAX).decode('ascii'))
            asked, text = float(data['asked']), data.get('list')
        except (OSError, ValueError, TypeError, KeyError, AttributeError, OverflowError, RecursionError):
            return 0.0, None
        return asked, text if isinstance(text, str) and text.isascii() else None

    def keep(self):
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            new = self.path.with_name(f'{self.path.name}.{os.getpid()}.new')
            new.write_text(json.dumps({'asked': self.asked, 'list': self.kept}), encoding='ascii')
            os.replace(new, self.path)
            return True
        except OSError:
            return False

    def newest(self):
        ours = knownmods.packaged()
        came = knownmods.read(self.kept.encode('ascii')) if self.kept else None
        return came if came is not None and came['number'] > ours['number'] else ours

    def due(self):
        """At most once a day; a clock that was put back does not hold it up for ever."""
        return not 0 <= self.now() - self.asked < ASK_EVERY_S

    def start(self):
        """Ask in the background when it is time. True when a question went out."""
        if not updatecheck.enabled(self.environ) or not self.due():
            return False
        self.asked = self.now()
        if not self.keep():   # not to be remembered: then it would ask at every start
            return False
        self.thread = threading.Thread(target=self.ask, name='x4mp-mods-list', daemon=True)
        self.thread.start()
        return True

    def ask(self):
        try:
            raw = self.fetcher()
        except Exception as error:   # noqa: BLE001 - no network, no such entry, too slow, another place: the list here counts
            self.log(f'netplay: known problems of mods: no list from the release page ({type(error).__name__}'
                     f'{f" {error.code}" if isinstance(error, urllib.error.HTTPError) else ""})')
            return
        came, have = knownmods.read(raw), self.newest()
        if came is None:
            self.log('netplay: known problems of mods: the release page\'s list cannot be used')
        elif came['number'] <= have['number']:
            self.log(f'netplay: known problems of mods: list {have["number"]} is the newest')
        else:
            self.kept = raw.decode('ascii')
            self.keep()
            self.log(f'netplay: known problems of mods: list {came["number"]} came new from the release page '
                     f'({len(came["mods"])} mod(s))')
            if self.on_new is not None:
                self.on_new()
