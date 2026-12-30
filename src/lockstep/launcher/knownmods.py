"""Known problems of other people's mods in a multiplayer game (docs/MODS.md, "Known problems of a mod").

known_mods.json is a short list of ours: one entry a mod that a finished game, or a report with both players' logs, has
shown to break a multiplayer game (class breaks) or to work in it only in part (limits). The Host form writes one line
under such a mod, the lobby names it to every player, and the launcher's log says which mods of a game are listed.

It is text and nothing else. No mod is turned off by it, no start or join is stopped, and it is no part of a session:
each PC reads its OWN list, so two players with different lists play the same game. A mod without an entry has no line,
which means that nothing is known of it, not that it was tested.

One entry (every value a string of plain characters; an entry that breaks a rule is left out, the others stay):
  id      the Workshop number, or for a mod outside the Workshop the id in its content.xml
  name    for the log and for whoever reads the list; the page shows the name the mod itself has
  class   breaks | limits
  text    one sentence without its full stop, at most TEXT_MAX characters
  seen    (optional) the newest version of the mod that showed it, written as in its content.xml
  fixed   (optional) the first version of the mod that WE have played without it
  from    (optional) the first version of X4 Online that copes with the mod as it is
number is the list's date and a counter (2026123001: the first of 30 Dec 2026): the higher number is the newer list."""
import datetime
import json
import os
from pathlib import Path
import re

from . import mods, updatecheck

FILE = Path(__file__).with_name('known_mods.json')
BYTES_MAX = 65536
ENTRIES_MAX = 400
TEXT_MAX = 110
LINES_MAX = 3                 # the lobby's lines at most; the log names every listed mod
AHEAD_DAYS = 2                # a list of a later date than this PC's day + 2 is no list of ours (time zones; a wrong number)
PLAIN = re.compile(r"[A-Za-z0-9][A-Za-z0-9 ,;:.()'+-]*[A-Za-z0-9)']")   # no link, no control character, none of X4's own codes
LINKLIKE = re.compile(r'\.[A-Za-z]|www', re.IGNORECASE)   # 'name.example': a full stop ends a sentence or splits a number
IDENT = re.compile(r'[A-Za-z0-9_][A-Za-z0-9_.\- ]{0,79}')
VERSION = re.compile(r'[0-9]{1,9}(?:\.[0-9]{1,9}){0,3}')
HEADS = {'breaks': ('Known problem in multiplayer', ' with version {} (yours is newer, not tried)'),
         'limits': ('Works in multiplayer with a limit', ' in version {} (yours is newer, not tried)')}


def plain(value, most):
    """True for a string that the page may show: plain characters only, at most `most`, nothing that looks like a link."""
    return (isinstance(value, str) and len(value) <= most and bool(PLAIN.fullmatch(value)) and not LINKLIKE.search(value))


def fault(entry):
    """What is wrong with one entry, or None."""
    if not isinstance(entry, dict):
        return 'not an entry'
    if not isinstance(entry.get('id'), str) or not IDENT.fullmatch(entry['id']):
        return 'id'
    if not plain(entry.get('name'), 60):
        return 'name'
    if entry.get('class') not in ('breaks', 'limits'):
        return 'class'
    if not plain(entry.get('text'), TEXT_MAX):
        return 'text'
    for key in ('seen', 'fixed', 'from'):
        if key in entry and not (isinstance(entry[key], str) and VERSION.fullmatch(entry[key])):
            return key
    return None


def day_of(number):
    """The day a list's number names, or None: 2026123001 is 30 Dec 2026."""
    if not isinstance(number, int) or isinstance(number, bool) or not 2026000000 <= number <= 2099999999:
        return None
    try:
        return datetime.date(number // 1000000, number // 10000 % 100, number // 100 % 100)
    except ValueError:
        return None


def read(raw, today=None):
    """The list in these bytes: {number, mods: [entries], left_out}, or None (malformed, too long, a date to come)."""
    if raw is None or len(raw) > BYTES_MAX:
        return None
    try:
        data = json.loads(raw.decode('ascii'))
    except (ValueError, RecursionError):
        return None
    if not isinstance(data, dict) or not isinstance(data.get('mods'), list):
        return None
    day = day_of(data.get('number'))
    if day is None or day > (today or datetime.date.today()) + datetime.timedelta(days=AHEAD_DAYS):
        return None
    kept, seen = [], set()
    for entry in data['mods'][:ENTRIES_MAX]:
        if fault(entry) is None and entry['id'].lower() not in seen:
            seen.add(entry['id'].lower())
            kept.append(entry)
    return {'number': data['number'], 'mods': kept, 'left_out': len(data['mods']) - len(kept)}


def packaged(path=None):
    """The list this version came with; an empty one when its file cannot be used."""
    try:
        with open(path or FILE, 'rb') as file:
            found = read(file.read(BYTES_MAX + 1))
    except OSError:
        found = None
    return found or {'number': 0, 'mods': [], 'left_out': 0}


# ---- one mod against the list ----

def newer(a, b):
    """True when a mod's version a is above b; None when they cannot be compared: X4 writes 3.15 as 315, so a version with
    points and one without are two ways of writing."""
    a, b = str(a or '').strip(), str(b or '').strip()
    if not VERSION.fullmatch(a) or not VERSION.fullmatch(b) or ('.' in a) != ('.' in b):
        return None
    left, right = ([int(part) for part in text.split('.')] for text in (a, b))
    width = max(len(left), len(right))
    return left + [0] * (width - len(left)) > right + [0] * (width - len(right))


def entry_of(mod, known, ours=''):
    """The list's entry that holds for this mod (an entry of mods.installed or of a game's record) in X4 Online's version
    `ours` ('': unknown), or None: not listed, a version we have played without the fault, or X4 Online copes with it."""
    names = {str(mod.get(key) or '').lower() for key in ('workshop', 'id')} - {''}
    entry = next((e for e in known['mods'] if e['id'].lower() in names), None)
    if entry is None:
        return None
    if 'fixed' in entry and newer(entry['fixed'], mod.get('version')) is False:
        return None
    if 'from' in entry and ours:
        try:
            if updatecheck.compare_versions(ours, entry['from']) >= 0:
                return None
        except ValueError:
            pass   # a version of ours that is written otherwise: the line stays
    return entry


def line(mod, known, ours=''):
    """The Host form's line under this mod, or None."""
    entry = entry_of(mod, known, ours)
    if entry is None:
        return None
    head, untried = HEADS[entry['class']]
    if 'seen' in entry and newer(mod.get('version'), entry['seen']):
        head += untried.format(entry['seen'])
    return f'{head}: {entry["text"]}.'


# ---- the launcher's side ----

class Known:
    """The list of this PC as the page's lines need it (netplay.Flow). ours: this X4 Online's version."""

    def __init__(self, log, ours='', load=packaged):
        self.log = log
        self.ours = ours
        self.load = load
        self.seen = None      # (the active mods as text, the lobby's lines): worked out once a game, asked five times a second

    def page_lines(self, entries):
        """{folder: line} of these installed mods."""
        known = self.load()
        found = {mod['folder']: line(mod, known, self.ours) for mod in entries}
        return {folder: text for folder, text in found.items() if text}

    def lobby(self):
        """The lobby's lines about the mods of the game that is being made or joined here, or None."""
        text, seen = os.environ.get(mods.ENV, ''), self.seen
        if seen is None or seen[0] != text:
            seen = self.seen = (text, self.lines(mods.active()))
        return seen[1]

    def anew(self):
        """The same with nothing worked out yet: a new list came (from a thread of its own, while the lobby may be reading)."""
        return Known(self.log, self.ours, self.load)

    def lines(self, active):
        if not active:
            return None
        known = self.load()
        found = [(mod, line(mod, known, self.ours)) for mod in active]
        found = [(mod, text) for mod, text in found if text]
        self.log(f'netplay: known problems of mods: list {known["number"]} with {len(known["mods"])} mod(s)'
                 + (f' ({known["left_out"]} malformed, left out)' if known['left_out'] else '') + ', in this game: '
                 + (', '.join(f'{mod["folder"]} {mod["version"]}'.strip() for mod, _text in found) or 'none'))
        return [f'Mod: {mods.label(mod)}. {text}' for mod, text in found[:LINES_MAX]] or None
