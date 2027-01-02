"""The mod's name in everything a player reads: python tools/dev/brand.py --check | --apply | --allowed [FILE ...]

The owner, 1 Jan 2027: the mod is called Silver's Multiplayer Mod, no longer X4 Online. The name stands in one place,
src/lockstep/launcher/modname.py; this tool finds the old one where somebody still writes it.

--check     fails (1) when a text a player reads has an old name, and says file, line and text; also when one of the copies
            of the name (COPIES) is not modname.py's, a module uses the name without its import, or the new name reads
            badly ("the Silver's ...").
--apply     puts the new name in, on any later commit too: it may run again and again. First the wordings (WORDINGS), then the
            full name where a text names the mod first and 'the mod' after that (not so in a guide about other mods: OURS).
            Python and Lua files are read as such, so the apostrophe ends no string. The tests' words follow. Only named, with
            'by hand', because a person has to decide: scripts (shell, PowerShell, batch, workflow), XML and release notes; a
            string that is nothing but the old name, for it may be the install folder; a sentence that has the new name too,
            for it may speak of the old one. Run --check after it and read the diff.
--allowed   the places that keep the old name on purpose, by reason (KEEP).

Comments and docstrings that still say the old name are counted, no more: nobody but us reads them, and who mends a line
mends its comment. Nothing outside this checkout is read or written."""
import argparse
import importlib.util
import io
import re
import sys
import tokenize
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[2]


def name_module():
    """modname.py by its path: the launcher's package is not loaded for two words."""
    spec = importlib.util.spec_from_file_location('modname', ROOT / 'src' / 'lockstep' / 'launcher' / 'modname.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


NAME = name_module().MOD_NAME
OLD = re.compile(r"X4 Online|X4 ONLINE|Silver's X4 MP Mod|X4 lockstep client|X4 Multiplayer(?= Mod\b| lobby\b|: public games)")
SPLIT = re.compile(r"""X4(?:\s*['"]\s*(?:\.\.)?\s*[rRfF]*['"]\s*|[ \t]*\n[ \t>#*-]*)Online""")   # in two pieces, or over a line's end
AWKWARD = re.compile(r"\b(?:the|an?|this)\s+(?:Silver's Multiplayer Mod|\{MOD_NAME\}|['\"] \.\. UI\.NAME)|"
                     r"(?:Silver's Multiplayer Mod|\{MOD_NAME\})'s\b|\bmods\s+other\s+than\s+the\s+mod\b", re.I)

# What a player reads: the launcher's texts, X4's pages and menus, the installer and its scripts, the guides. kind: how it is
# read. 'package' takes the name from modname.py, 'page' from UI.NAME; the others hold it in words; 'by hand' is only named.
READ = (('src/lockstep/launcher/*.py', 'package'), ('src/lockstep/webmap/*.py', 'python'), ('src/lockstep/master/*.py', 'python'),
        ('src/lockstep/webmap/*.html', 'by hand'), ('src/lockstep/base/**/*.xml', 'by hand'),
        ('tools/*.py', 'python'), ('tools/dev/perf_bench.py', 'python'),
        ('tools/dev/native_gate_lobby.lua', 'page'), ('tools/dev/native_gate_*.lua', 'lua'), ('tools/dev/native_gate_*.xml', 'by hand'),
        ('tools/linux/*', 'by hand'), ('tools/mac/*', 'by hand'), ('tools/server_package/*', 'by hand'), ('tools/*.ps1', 'by hand'),
        ('.github/workflows/*.yml', 'by hand'), ('README.md', 'markdown'), ('docs/*.md', 'markdown'),
        ('docs/release-notes/*.md', 'by hand'))   # notes may speak of the old name on purpose
# What follows those words and nobody plays with: --apply writes it, --check does not ask for it.
FOLLOW = (('tests/*.py', 'python'), ('tools/dev/page_preview_*.json', 'json'), ('tools/dev/restart_progress_sim.py', 'python'))
OWN = ('tools/dev/brand.py', 'tests/test_brand_name.py', 'src/lockstep/launcher/modname.py')   # they speak of both names
OURS = ('docs/MODS.md',)   # about other mods: 'the mod' is one of those there, so ours has its full name every time, or 'our ...'

LOGS = {'log', 'emit', '_kit_log', 'play_log', 'DebugError', 'note_row'}   # a call of these writes a row for us, in Python and Lua
LOG_WHY = 'a row of our own logs: reports of all versions are searched by the same words'
# The places that keep the old name: (files, the words around it, why). Only there --check says nothing.
KEEP = (
    ('*', r"""[\\/]X4 Online\b(?!(?: \([^()]*\))?\.(?:lnk|command)\b)|\bX4 Online(?=\\\\|/|\\(?!n|t|"|'))|\+ 'X4 Online' \+|(?<=LOCALAPPDATA )'X4 Online'|"""
     r"""(?<= / )'X4 Online'""",
     'the install folder and the registry keys: saves, settings and every installed version are found there'),
    ('*', r"(?:RELEASE_)?FOLDER *= *'X4 Online'|\bfolder `X4 Online`", 'the install folder, by its name'),
    ('*', r'X4 Online \((?:installed|helper)\)', 'two shortcuts inside the install folder: installer and launcher open them by these names'),
    ('*', r"""(?:was|were|still|now|version) called ["'`*]*X4 Online|\b[Ff]ormerly ["'`*]*X4 Online|old name, X4 Online|"""
     r"""\(before: "?X4 Online|[Uu]ntil January 2027[^\n]{0,30}X4 Online|X4 Online["'`*]* is now (?:called )?["'`*]*(?:Silver's Mu|\{MOD_N)|"""
     r"""\(or ["']{1,2}(?:Remove )?X4 Online["']|\$modName, 'X4 Online'\)|(?:RELEASE_)?OLD_NAMES? ?= ?.*""",
     'says what the mod was called before: who has an old icon, entry or guide must find it'),
    ('*', r'\[(?:\.\.\. |\\\.\\\.\\\. )?X4 Online report', 'marks inside report files: our tools put reports of all versions together by them'),
    ('*', r'X4 Online level=', LOG_WHY),
    ('src/lockstep/launcher/steamplay.py', r"""\bby='(?:the X4 Online icon'|"X4 Online" in the Start menu, or an entry pinned)""", LOG_WHY),
    ('tests/*.py', r"(?:a start: the |this start ends here: |X4s running: )X4 Online|Play starts X4 Online for Steam user", LOG_WHY),
    ('tests/*.py', r'X4 Online test universe', 'a test universe of ours: its files in tests/fixtures are as their maker wrote them'),
    ('tools/dev/native_gate_probe.lua', r"'X4 Online: '", "the name of a save: the launcher knows a session's saves by it (profile.SESSION_NAMES)"),
    ('tests/test_launcher_load_guard.py', r'X4 Online: the connection was lost', 'the name of that save'),
    ('docs/NETPLAY.md', r'(?s)Proven on the Windows laptop \(.*?\n\n|\*\*23 Nov night, the product path.*?\n\n\n?', 'a dated record of what was played'),
    ('docs/release-notes/0.26.4.md', r'X4 Online', 'the notes of an old release, as its players read them'),
    ('src/lockstep/launcher/updatecheck.py', r"'X4 Online v0", 'a label of an old release, as an example'),
    ('tests/test_update_check.py', r"normalize_version\('X4 Online v0", 'a label of an old release'),
)
# Wordings, in this order, before the name is put in (X4 Online in the new words becomes the name by the rule above). A space
# matches any break of the text: a line's end, the end of one string and the beginning of the next.
WORDINGS = [(re.compile(old.replace(' ', r'(?:[ \t\n]|\ue000)+')), new) for old, new in (
    (r'\bX4 Online\b', 'X4 Online'),   # first its own two words into one line
    (r"""(?<![\w\\])'([^'"\n]*X4 Online[^'"\n]*)'(?!\w)""", r'"\1"'),   # a text inside the text, whose quotes its apostrophe would end
    # the server is ours, not the mod's
    (r"\b([Tt]?he|no|this|our) X4 Online server\b", r'\1 lobby server'), (r'\b([Aa])n X4 Online server\b', r'\1 lobby server'),
    (r'\bNo X4 Online server\b', 'No lobby server'), (r'(--who=)X4 Online server\b', r'\1X4 Online server'),
    # its icon, by what stands under it
    (r'\b([Tt])he X4 Online (icon|shortcuts?)\b', r'\1he "X4 Online" \2'),
    # a version, a copy, what belongs to it
    (r"\b[Aa]n installed X4 Online's own\b", "the installed mod's own"),
    (r'\b((?:[Aa]n|[Aa]ny|[Yy]our|[Tt]he) installed|[Aa] registered|[Aa] second) X4 Online\b', r'\1 copy of X4 Online'),
    (r'\bno X4 Online is installed( any more)?\b', r'X4 Online is not installed\1'),
    (r'\bleft no X4 Online at all\b', 'left nothing of the mod at all'),
    (r'\b([Aa]n|[Nn]o|[Ee]very|[Aa]ny) X4 Online install(?:ation)?\b', r'\1 install of X4 Online'),
    (r'\b([Aa]n|[Nn]o|[Ee]very|[Aa]ny) X4 Online installer\b', r'\1 installer of X4 Online'),
    (r'\b([Aa])n X4 Online (helper|game|release|kit|report|page)\b', r'\1 \2 of X4 Online'),
    (r'\b([Aa])n X4 Online (?=that\b)', r'\1 version of X4 Online '),
    (r'\bWindows X4 Online\b', 'Windows version of X4 Online'),
    (r'\b([Tt]his|newest|newer|older|[Oo]ther|[Aa]nother|same|first|[Ee]very|whatever|[Aa]ny|whose) X4 Online(?: version)?\b',
     r'\1 version of X4 Online'),
    (r'\bsince X4 Online (?=\d)', 'since '),
    (r"\b([Tt])he X4 Online (?:helper's log|logs?)\b", r"\1he mod's log"),
    (r'\b([Tt])he X4 Online (helper|folder|app|page|menu|installer|profile|report|launcher)\b', r"\1he mod's \2"),
    (r"(?<=game's) X4 Online report\b", ' report'),
    (r'\b([Tt])he X4 Online GitHub Releases page\b', r"\1he mod's releases page on GitHub"),
    (r'\bfor X4 Online multiplayer saves\b', 'for your multiplayer saves'), (r'\bdefault X4 Online saves folder\b', 'default saves folder'),
    (r'\bSends the mod\'s log of your\b', "Sends the mod's logs of your"),
    (r'\bX4 Online Live (?:Galaxy Web )?Map\b', 'X4 Online: live map'),
    # the page's and the window's: one line there is short, or the name stands above it already
    (r'\bX4 Online v(?=[\d\'"{])', 'Version '), (r'^X4 Online itself$', 'The mod itself'),
    (r'\bX4 Online has said nothing more of your report for\b', 'Nothing more was heard of your report for'),
    (r'\bX4 Online cannot start X4 for multiplayer now\.', 'X4 cannot be started for multiplayer now.'),
    (r'\bX4 Online stopped waiting: ', 'Stopped waiting: '),
    (r'\bThis is taking too long: X4 Online is waiting for\b', 'This is taking too long: the mod is waiting for'),
    (r'^X4 Online to start$', 'its own start'),
    (r'\bX4 Online (used|uses) X4 from\b', r'The mod \1 X4 from'),
    (r"\bX4 Online looks for X4 in the game folders\b", 'The mod looks for X4 in the game folders'),
    (r'\bis not an X4 X4 Online can use\b', 'holds no X4 the mod can use'),
    (r"\bif you want X4 Online to start it again\b", 'if you want the mod to start it again'),
    (r'\bX4 Online is starting X4 already \(from an earlier click\)', 'The mod is starting X4 already (from an earlier click)'),
    (r'\bstart X4 Online anew\b', 'start the mod anew'),
    (r'\bX4 Online is starting a second X4 in the background\b', 'The mod is starting a second X4 in the background'),
    (r'\bevery player closes X4 Online and starts it again\b', 'every player closes the mod and starts it again'),
    (r"\bAn X4 window of X4 Online's is still open\b", "One of the mod's own X4 windows is still open"),
    (r'\(on the desktop, or "X4 Online \(play\)" in the Start menu\)', '(on the desktop or in the Start menu)'),
    (r'\bX4 Multiplayer lobby\b', 'X4 Online: lobby'), (r'\bX4 Multiplayer: public games\b', 'X4 Online: public games'),
    (r'\bX4 lockstep client\b', 'X4 Online'),
)]
OUR_WORDINGS = [(re.compile(rf"\b{the}he X4 Online (?=(?!server|icon|shortcut)[a-z])"), new) for the, new in (('T', 'Our '), ('t', 'our '))]

# The copies of the name, for files that cannot import modname.py: (file, the line, its group 1 is the name).
COPIES = (('src/lockstep/launcher/progresswin.py', r'^MOD_NAME = "([^"]*)"'), ('tools/dev/native_gate_lobby.lua', r'^UI\.NAME = "([^"]*)"'),
          ('tools/dev/native_gate_syncview.lua', r'^M\.MOD_NAME = "([^"]*)"'), ('tools/make_playtest_msi.py', r'^RELEASE_NAME = "([^"]*)"'),
          ('tools/X4-Online-repair.ps1', r'^\$modName = "([^"]*)"'), ('tools/linux/install.sh', r'^MOD_NAME="([^"]*)"'),
          ('tools/linux/uninstall.sh', r'^MOD_NAME="([^"]*)"'), ('tools/linux/x4-online', r'^MOD_NAME="([^"]*)"'),
          ('tools/linux/install-native.sh', r'^MOD_NAME="([^"]*) \(native Linux\)"'),
          ('tools/linux/uninstall-native.sh', r'^MOD_NAME="([^"]*) \(native Linux\)"'),
          ('tools/linux/x4-online-native', r'^MOD_NAME="([^"]*) \(native Linux\)"'),
          ('tools/mac/install-crossover.command', r'^MOD_NAME="([^"]*)"'), ('tools/mac/uninstall-crossover.command', r'^MOD_NAME="([^"]*)"'))

# ---- a text in new words ----
BREAK, FULL, TURN = '\ue000', '\ue001', '\ue002'   # where one string of a text ends and the next begins; the full name; a line's end
NAMED = re.compile(NAME.replace(' ', r'\s+') + '|' + FULL)
SAFE, HOLE = '\ue100', '\uf000'       # one each for an old name that stays (KEEP) and for an f-string's {...}, from here on
STARTS = re.compile(r'(?:^|[.!?]["\')*]*\s+|\n[ \t]*\n\s*|\n\s*(?:[-*]|\d+\.)\s+|(?:^|\n)\s*(?:[-*>|]|\d+\.|#+)\s*)$')
CLOSED = re.compile(r'</(?:title|h\d|p|li|t[dh])>')   # a web page: behind its title, a heading, a paragraph another text begins
SENTENCE = re.compile(rf'[.!?]["\')*`]*[\s{BREAK}]+|\n[ \t]*\n|\n\s*(?:[-*>|]|\d+\.|#+)\s|{CLOSED.pattern}')   # where one ends


def worded(new):
    """A wording's replacement: a break of the text inside the old words stands behind the new ones."""
    def put(match):
        old, text = match.group(), match.expand(new)
        line = re.search(r'\n[ \t]*', old)
        return text + BREAK * (old.count(BREAK) - text.count(BREAK)) + (TURN + line.group() + TURN if line and '\n' not in text else '')
    return put


def both(text):
    """Where the old names stand whose sentence has the new one too: {start}."""
    found, at = set(), 0
    for end in [*(m.end() for m in SENTENCE.finditer(text)), len(text)]:
        if NAMED.search(text, at, end):
            found |= {m.start() for m in OLD.finditer(text, at, end)}
        at = end
    return found


def words(text, marked=False, ours=False):
    """(`text` with the new name in it, [(the string of it, the line in that string)] of old names a person has to look at:
    both). FULL at its first mention, in quotes (an icon, a label) and, with marked (markdown), in bold and code and with its
    address behind it; 'the mod' after that, and where something belongs to it. ours (OURS): FULL every time, and 'our' where
    something belongs to it."""
    for pattern, new in (OUR_WORDINGS if ours else []) + WORDINGS:
        text = pattern.sub(worded(new), text)
    text = re.sub(f'{TURN}(\\n[ \\t]*){TURN} ?', r'\1', text)
    out, at, named, hands, left = '', 0, False, [], both(text)
    for match in re.finditer(rf"{OLD.pattern}|{NAMED.pattern}", text):
        named = named and not CLOSED.search(text, at, match.start())
        out += text[at:match.start()]
        at = match.end()
        paragraph = re.split(r'\n[ \t]*\n', out)[-1]
        label = paragraph.count('"') % 2 or marked and (
            paragraph.count('`') % 2 or out.endswith('**') or text.startswith(' (`Unofficially-Online/', at))   # what the terms are on
        owns = text.startswith("'s", at)
        start = STARTS.search(out.replace(BREAK, ''))
        if match.start() in left:
            before = text[:match.start()].split(BREAK)
            hands.append((len(before) - 1, before[-1].count('\n')))
        if match.start() in left or not OLD.fullmatch(match.group()):
            out += match.group()
            named = True
        elif match.group().isupper():
            out += NAME.upper()
        elif ours and owns:
            out += 'Our' if start else 'our'
            at += 2
        elif not ours and (owns or named and not label):
            out += 'The mod' if start else 'the mod'
        else:
            out += FULL
            named = True
    return out + text[at:], hands


class Hand(Exception):
    """A place this tool does not write: a person does."""


def bare(body):
    """A string's source between its quotes, with its quotes bare; every other escape as it is."""
    return re.sub(r"""\\(['"])|(\\.)""", lambda m: m.group(1) or m.group(2), body, flags=re.S)


def close(body, quote, raw=False, inner='', fixed=False):
    """body between quotes: the ones it had, the other ones when its own stand in it (fixed: never, JSON knows one kind), else
    escaped. inner: what an f-string's braces hold (before Python 3.12 it cannot hold the quotes around it)."""
    if len(quote) > 1:
        return quote + body + quote.replace('[', ']')
    other = '"' if quote == "'" else "'"
    if quote in body and other not in body + inner and not fixed:
        quote = other
    elif quote in body:
        if raw:
            raise Hand('a raw string with both quotes')
        body = body.replace(quote, '\\' + quote)
    return quote + body + quote


# ---- the strings of a file ----
class Piece(NamedTuple):
    start: int
    end: int
    prefix: str     # r, f ... (Python)
    quote: str
    kind: str       # 'text', 'log', 'doc' (a docstring) or 'comment'
    unit: int       # the strings of one text have one number


def python_pieces(source):
    """The strings and comments of a Python file. An f-string is one piece, on every Python version."""
    starts = [0]
    for line in source.split('\n'):
        starts.append(starts[-1] + len(line) + 1)
    pieces, calls, closed, fstart, depth, unit = [], [], '', None, 0, 0
    fresh, last, line_pieces = True, None, []     # a new logical line; the token before; the line's strings

    def add(start, end, kind):
        text = source[start:end]
        if kind == 'comment':
            pieces.append(Piece(start, end, '', '', kind, -1))
            return
        prefix, quote = re.match(r"""([A-Za-z]*)('''|\"\"\"|'|")""", text).groups()
        pieces.append(Piece(start, end, prefix, quote, 'log' if LOGS & set(calls) else 'text', unit))
        line_pieces.append(len(pieces) - 1)
    for token in tokenize.generate_tokens(io.StringIO(source).readline):
        kind = tokenize.tok_name[token.type]
        start, end = (starts[row - 1] + column for row, column in (token.start, token.end))
        if kind in ('FSTRING_START', 'TSTRING_START'):
            fstart = start if depth == 0 else fstart
            depth += 1
            continue
        if kind in ('FSTRING_END', 'TSTRING_END'):
            depth -= 1
            if depth:
                continue
            kind, start = 'STRING', fstart
        elif depth:
            continue
        if kind in ('NL', 'INDENT', 'DEDENT'):
            continue
        if kind == 'COMMENT':
            add(start, end, 'comment')
            continue
        if kind == 'STRING':
            unit += last != 'STRING'
            add(start, end, 'text')
        elif kind == 'NEWLINE':
            if fresh and line_pieces:   # a line of strings alone: a docstring
                for index in line_pieces:
                    pieces[index] = pieces[index]._replace(kind='doc')
            fresh, last, line_pieces = True, None, []
            continue
        else:
            fresh = False
            if token.string in ('(', '[', '{'):
                calls.append(last if token.string == '(' and last not in (None, 'STRING') else '')
            elif token.string in (')', ']', '}') and calls:
                closed = calls.pop()
        last = 'STRING' if kind == 'STRING' else closed if token.string == ')' else token.string
    return pieces


LUA = re.compile(r"""--\[(=*)\[.*?\]\1\]|--[^\n]*|\[(=*)\[.*?\]\2\]|'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|(?:UI\.|M\.MOD_)NAME\b|"""
                 r"""[A-Za-z_]\w*|[()]|\s+|.""", re.S)


def lua_pieces(source):
    """The strings and comments of a Lua file, and the name where a text takes it from its constant; what '..' joins is one text."""
    pieces, calls, closed, last, unit, joined = [], [], '', '', 0, False
    for match in LUA.finditer(source):
        text = match.group()
        if text.isspace():
            continue
        if text.startswith('--'):
            pieces.append(Piece(match.start(), match.end(), '', '', 'comment', -1))
            continue
        constant = text in ('UI.NAME', 'M.MOD_NAME')
        if constant or text[0] in '\'"' or re.match(r'\[=*\[', text):
            quote = 'name' if constant else text[0] if text[0] in '\'"' else re.match(r'\[=*\[', text).group()
            unit += not joined
            if re.fullmatch(r'[A-Za-z_]\w*|\)', last or '-') and last not in ('return', 'and', 'or', 'not', 'then', 'else', 'do', 'in'):
                quote = 'call'   # f'text': no name can be joined in there
            pieces.append(Piece(match.start(), match.end(), '', quote, 'log' if LOGS & set(calls) else 'text', unit))
            joined = True
            last = text
            continue
        if text == '(':
            calls.append(last if last != ')' else closed)
        elif text == ')' and calls:
            closed = calls.pop()
        if text in (',', ';', '=', '{', '}', 'and', 'or', 'then', 'return', 'function', 'end'):
            joined = False
        last = text
    return pieces


def json_pieces(source):
    """Each string of a JSON file is a text."""
    return [Piece(m.start(), m.end(), '', '"', 'text', index) for index, m in enumerate(re.finditer(r'"(?:[^"\\]|\\.)*"', source))]


def markdown_pieces(source):
    """A section, from one heading to the next, is a text."""
    marks = [0, *(m.start() for m in re.finditer(r'(?m)^#{1,6} ', source)), len(source)]
    return [Piece(a, b, '', '', 'text', index) for index, (a, b) in enumerate(zip(marks, marks[1:])) if b > a]


PIECES = {'package': python_pieces, 'python': python_pieces, 'page': lua_pieces, 'lua': lua_pieces, 'json': json_pieces,
          'markdown': markdown_pieces}


# ---- a file ----
class Place(NamedTuple):
    file: str
    line: int
    text: str
    kind: str       # 'text', 'doc', 'comment': a Piece's; 'copy' and 'awkward' for the other two checks
    why: str = ''   # KEEP's reason, '' when there is none


def kept(name, source):
    """[(start, end, reason)] of KEEP in this file."""
    return [(m.start(), m.end(), why) for files, pattern, why in KEEP if files == '*' or Path(name).match(files)
            for m in re.finditer(pattern, source)]


def places(name, source, kind):
    """Every old name in a file, with what it stands in and, where it stays on purpose, why."""
    spans = kept(name, source)
    pieces = PIECES[kind](source) if kind in PIECES else []
    found = []
    for match in [*OLD.finditer(source), *SPLIT.finditer(source)]:
        at = match.start()
        piece = next((p for p in pieces if p.start <= at < p.end), None)
        why = next((reason for start, end, reason in spans if start <= at < end), '')
        line = source.count('\n', 0, at) + 1
        stands_in = piece.kind if piece else 'text'
        found.append(Place(name, line, source.split('\n')[line - 1].strip(), 'text' if stands_in == 'log' else stands_in,
                           why or (LOG_WHY if stands_in == 'log' else '')))
    return found


def rewritten(name, source, kind):
    """The file with the new name in it, and [(line, why)] of what a person has to write."""
    spans, hands, edits = kept(name, source), [], []
    units = {}
    for piece in PIECES[kind](source):
        if piece.kind == 'text':
            units.setdefault(piece.unit, []).append(piece)
    for pieces in units.values():
        if not any(OLD.search(source, p.start, p.end) for p in pieces):
            continue
        stays, holes, bodies = [], [], []
        for p in pieces:
            if p.quote == 'name':
                bodies.append(FULL)
                continue
            body, at = '', p.start
            for match in OLD.finditer(source, p.start, p.end):
                if any(start <= match.start() < end for start, end, _ in spans):
                    body += source[at:match.start()] + chr(ord(SAFE) + len(stays))
                    stays.append(match.group())
                    at = match.end()
            body += source[at:p.end]
            if p.quote:
                body = body[len(p.prefix) + len(p.quote):len(body) - len(p.quote)] if p.quote != 'call' else body
            if 'f' in p.prefix.lower():
                body = re.sub(r'\{\{|\}\}|\{(?:[^{}]|\{[^{}]*\})*\}', lambda m: hole(m.group(), holes), body)
            bodies.append(body if 'r' in p.prefix.lower() or not p.quote else bare(body))
        text = BREAK.join(bodies)
        if kind != 'markdown' and text.replace(BREAK, '').strip() == 'X4 Online':
            hands.append((source.count('\n', 0, pieces[0].start) + 1, "nothing but the name: a text gets the new one; the install "
                          "folder keeps the old one, written as / 'X4 Online' or with a row in KEEP"))
            continue
        text, told = words(text, kind == 'markdown', name in OURS)
        hands += [(source.count('\n', 0, pieces[piece].start) + 1 + lines, 'the new name is in this sentence too: if it speaks of the '
                   'old one on purpose, that stays, with a row in KEEP') for piece, lines in told]
        new = text.split(BREAK)
        if len(new) != len(bodies):
            hands.append((source.count('\n', 0, pieces[0].start) + 1, 'its strings do not fit the new words'))
            continue
        for p, old, text in zip(pieces, bodies, new):
            if text == old:
                continue
            try:
                done = written(p, text, kind, holes)
            except Hand as why:
                hands.append((source.count('\n', 0, p.start) + 1, str(why)))
                continue
            edits.append((p.start, p.end, re.sub('[\ue100-\uefff]', lambda m: stays[ord(m.group()) - ord(SAFE)], done)))
    for start, end, text in sorted(edits, reverse=True):
        source = source[:start] + text + source[end:]
    return source, hands


def hole(text, holes):
    if text in ('{{', '}}'):
        return text
    if text == '{MOD_NAME}':
        return FULL
    holes.append(text)
    return chr(ord(HOLE) + len(holes) - 1)


def written(piece, text, kind, holes):
    """A piece's new source."""
    if piece.quote == 'call':
        raise Hand('a call without brackets')
    if not piece.quote:   # markdown
        return text.replace(FULL, NAME)
    if kind == 'page' and piece.quote in ('"', "'") and FULL in text:
        parts = [close(part, piece.quote) if part else '' for part in text.split(FULL)]
        return ' .. '.join(part for pair in zip(parts, ['UI.NAME'] * (len(parts) - 1) + ['']) for part in pair if part)
    prefix, raw = piece.prefix, 'r' in piece.prefix.lower()
    if kind == 'package' and 'b' in prefix.lower() and FULL in text:
        raise Hand('bytes')
    if kind == 'package' and FULL in text:
        if 'f' not in prefix.lower():
            if r'\N{' in text:
                raise Hand('a string with a named character')
            prefix = 'f' + prefix.lower().replace('u', '')
            text = text.replace('{', '{{').replace('}', '}}')
        text = text.replace(FULL, '{MOD_NAME}')
    done = close(text.replace(FULL, NAME), piece.quote, raw, ''.join(holes), kind == 'json')
    return prefix + re.sub('[\uf000-\uf8ff]', lambda m: holes[ord(m.group()) - ord(HOLE)], done)


def with_import(source):
    """A module of the launcher that says MOD_NAME has it from modname.py."""
    if not re.search(r'\{MOD_NAME\}|\bMOD_NAME\b', source) or re.search(r'(?m)^MOD_NAME = |^from \.modname import .*\bMOD_NAME\b', source):
        return source
    if re.search(r'(?m)^from \.modname import ', source):
        return re.sub(r'(?m)^(from \.modname import )(.*)$', lambda m: m.group(1) + ', '.join(
            sorted({'MOD_NAME', *m.group(2).split(', ')}, key=lambda n: (not n.isupper(), n))), source, count=1)
    imports = list(re.finditer(r'(?m)^(?:from [.\w]+ import (?:\((?:[^()]*)\)|[^\n(]*)|import [^\n]+)\n', source))
    own = [m for m in imports if m.group().startswith('from .')] or imports
    at = own[-1].end()
    blank = '' if own[-1].group().startswith('from .') else '\n'
    return source[:at] + blank + 'from .modname import MOD_NAME\n' + source[at:]


# ---- the checkout ----
def files(patterns, only=()):
    """{file: kind} of the patterns, the first that fits; only: names or parts of names."""
    found = {}
    for pattern, kind in patterns:
        for path in sorted(ROOT.glob(pattern)):
            name = path.relative_to(ROOT).as_posix()
            if path.is_file() and name not in OWN and name not in found and (not only or any(part in name for part in only)):
                found[name] = kind
    return found


def text_of(name):
    """(its text with plain line ends, whether the file has Windows'), None for a picture."""
    data = (ROOT / name).read_bytes()
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        return None, False
    return text.replace('\r\n', '\n'), '\r\n' in text


def survey(only=(), patterns=READ + FOLLOW):
    """Every old name in the files: [Place], those that stay (why) as well."""
    found = []
    for name, kind in files(patterns, only).items():
        text, _ = text_of(name)
        if text and (OLD.search(text) or SPLIT.search(text)):
            found += places(name, text, kind)
    return found


def check(only=(), found=None):
    """What is wrong: [Place] with the old name in a text a player reads, a bad wording, a copy of the name that differs."""
    wrong = [p for p in (survey(only, READ) if found is None else found) if not p.why and p.kind == 'text' and p.file in files(READ, only)]
    for name, kind in files(READ, only).items():
        text, _ = text_of(name)
        if kind == 'package' and with_import(text) != text:   # a merge can bring the name and lose this line
            wrong.append(Place(name, 1, 'MOD_NAME is used here and not imported from modname.py', 'import'))
        for match in AWKWARD.finditer(text or ''):
            line = text.count('\n', 0, match.start()) + 1
            wrong.append(Place(name, line, text.split('\n')[line - 1].strip(), 'awkward'))
    for name, pattern in COPIES:
        if only and not any(part in name for part in only):
            continue
        match = re.search(pattern, text_of(name)[0], re.M) if (ROOT / name).is_file() else None
        if match is None or match.group(1) != NAME:
            wrong.append(Place(name, 1, f'the name there is {match and match.group(1)!r}, in modname.py {NAME!r}', 'copy'))
    return wrong


def apply(only=()):
    """Writes the new name; ([file], [(file, line, why)] for a person)."""
    changed, hands = [], []
    for name, kind in files(READ + FOLLOW, only).items():
        text, windows = text_of(name)
        if text is None:
            continue
        new, old = text, OLD.search(text) or SPLIT.search(text)
        if old and kind in PIECES:
            new, more = rewritten(name, text, kind)
            hands += [(name, line, why) for line, why in more]
        new = with_import(new) if kind == 'package' else new
        if new != text:
            (ROOT / name).write_bytes((new.replace('\n', '\r\n') if windows else new).encode('utf-8'))
            changed.append(name)
        hands += [(name, p.line, 'write it in there: ' + p.text[:110]) for p in (places(name, new, kind) if old else ())
                  if not p.why and p.kind == 'text' and not any(name == hand[0] and p.line == hand[1] for hand in hands)]
    return changed, hands


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    what = parser.add_mutually_exclusive_group(required=True)
    for option in ('--check', '--apply', '--allowed'):
        what.add_argument(option, action='store_true')
    parser.add_argument('files', nargs='*', help='only files whose path holds one of these')
    args = parser.parse_args(argv)
    if args.apply:
        changed, hands = apply(args.files)
        print('\n'.join([*(f'written   {name}' for name in changed),
                         *(f'by hand   {name}:{line}: {why}' for name, line, why in hands)] or ['nothing to write']))
        return 0
    found = survey(args.files)
    stays = {}
    for place in found:
        if place.why:
            stays.setdefault(place.why, []).append(place)
    if args.allowed:
        for why, there in stays.items():
            print(f'{len(there)} x {why}')
            for place in there:
                print(f'    {place.file}:{place.line}: {place.text[:150]}')
        return 0
    wrong = check(args.files, found)
    for place in wrong:
        print(f'{place.file}:{place.line}: {place.kind}: {place.text[:170]}')
    comments = sum(not place.why and place.kind != 'text' for place in found)
    print(f'brand: {len(wrong)} to mend, {sum(map(len, stays.values()))} kept on purpose (--allowed), {comments} in our own comments')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
