"""The session save's written-out texts in this player's own language (18 Dec, a player report: "only some elements revert
the language").

X4 shows most of its text from references ({page,id}) in the language of the PC that draws it, but some texts are
resolved when they are made and stored in the save as plain text: a mission offer's name and description, a mission's
objectives, logbook entries, discounts, the names of some rooms. A session save is made on one PC (the host's prepare,
the saver of a hot join or a resync), so on every other player's PC those texts showed in the saver's language, and every
new one (made by the scripts during play, on each PC in its own language) in the player's own.

Before X4 loads a session save, the launcher writes the save into the profile with those texts in this PC's language:
each text is looked up in the saver's language files (found by matching: the language whose files hold most of the save's
texts), and replaced by the same lines of this PC's own language files. A text is replaced only when it is wholly made of
the game's own lines, joined by numbers, punctuation and line breaks ('2x ' + a ware's name, '14) ' + a tutorial's
title), or fits a line of the game that has one or more placeholders ('%s', '%1', '$NAME$'); anything else stays as it
was (a player's own names, generated people's names). Only the copy in the profile changes, never the session's file
(its SHA-256 is what the PCs compare) and nothing the simulation reads: the texts are presentation, as the lines the
scripts make during play are already in each PC's own language on every PC.

The language of this PC: X4LS_CLIENT_LANGUAGE for its client (tests), else the view's lang.dat (Steam's language setting,
what X4 reads). X4LS_SAVE_TEXT=0 leaves the save as it is."""
import gzip
import html
import os
import re
import shutil
from collections import Counter, defaultdict
from pathlib import Path

from . import gamedata

ENV = 'X4LS_SAVE_TEXT'
LANG_FILE = 'lang.dat'
# X4's languages (the order the source language is tried in after this PC's own and English)
KNOWN = (44, 49, 33, 39, 34, 7, 48, 55, 81, 82, 86, 88, 42, 380)
# The elements whose attributes hold resolved text, and those attributes (a logbook entry: one with a title)
TAGS = re.compile(rb'<(offer|objective|entry|discount|component class="navcontext")(?=[\s/>])[^>]*>')
ATTRS = re.compile(rb'\b(name|description|text|title)="([^"{][^"]*)"')
WHICH = {b'offer': (b'name', b'description'), b'objective': (b'name', b'text'), b'entry': (b'title', b'text'),
         b'discount': (b'name',), b'component class="navcontext"': (b'name',)}
NEWLINE_SAVED = '[\\012]'        # X4 writes a line break inside an attribute as these six characters
LETTER = re.compile(r'[^\W\d_]')
COUNT_X = re.compile(r'(?<=\d)x\b')   # '2x ': a count before a ware's name
PLACEHOLDER = re.compile(r'%[sdu]|%\d|\$[A-Z_]+\$')
MAX_DP = 400                   # longer texts are only looked up whole, line by line and by template
STRONG_MATCH_MIN = 24          # own-language exact matches needed (with >= 1/3 ratio) to skip scanning 13 foreign catalogs
class _TableCache(dict):
    """Dict for `table()` that also resets reverse-set and copy caches on `.clear()`."""

    def clear(self):
        super().clear()
        _reverse_sets.clear()
        _copy_cache.clear()


_tables = _TableCache()
_reverse_sets = {}
_copy_cache = {}
_COPY_CACHE_MAX = 64


def _file_sig(path):
    """Identity tuple for a file that matches across hardlinks and directory junctions."""
    st = path.stat()
    if st.st_ino:
        return (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns)
    return (os.path.realpath(path), st.st_size, st.st_mtime_ns)


def _game_key(game):
    """Canonical key for a game installation's text catalogs and loose t/ files (shared across hardlinked/junctioned views)."""
    root = Path(game)
    items = []
    try:
        for ext, cat in gamedata.catalogs(root):
            items.append(('cat', ext, cat.name, _file_sig(cat)))
        for ext, folder in gamedata.layers(root):
            t_dir = Path(folder) / 't'
            if t_dir.is_dir():
                for path in sorted(t_dir.rglob('*.xml')):
                    if path.is_file():
                        items.append(('t', ext, path.relative_to(folder).as_posix(), _file_sig(path)))
    except OSError:
        return (os.path.realpath(root),)
    return tuple(items) if items else (os.path.realpath(root),)


def enabled(environ=None):
    return (environ if environ is not None else os.environ).get(ENV, '1') != '0'


def own_language(game, k=None, environ=None):
    """This PC's X4 language: the test's X4LS_CLIENT_LANGUAGE for client k, else the view's lang.dat; None unknown."""
    environ = environ if environ is not None else os.environ
    if k is not None:
        for part in (environ.get('X4LS_CLIENT_LANGUAGE') or '').split(','):
            head, _, value = part.partition(':')
            if head.strip().isdigit() and value.strip().isdigit() and int(head) == int(k):
                return int(value)
    try:
        text = (Path(game) / LANG_FILE).read_text(encoding='ascii', errors='replace').strip()
    except OSError:
        return None
    return int(text) if text.isdigit() else None


def table(game, language):
    """(forward {(page, id): text}, reverse {text: [(page, id)]}) of the game's text in this language, as X4 shows it; cached
    per game installation and language. Empty when the game has no files of this language."""
    key = (_game_key(game), int(language))
    if key not in _tables:
        raw = {}
        for data in gamedata.text_files(game, language):
            try:
                raw.update(gamedata.text_table(data))
            except Exception:   # a broken file: its lines are not used
                continue
        _tables[key] = build(raw)
        _reverse_sets[key] = _tables[key][1]
    return _tables[key]


def _reverse_lookup(game, language):
    """Fast reverse-only lookup dict for language scoring without compiling placeholder templates."""
    key = (_game_key(game), int(language))
    if key in _reverse_sets:
        return _reverse_sets[key]
    if key in _tables:
        _reverse_sets[key] = _tables[key][1]
        return _tables[key][1]
    raw = {}
    for data in gamedata.text_files(game, language):
        try:
            raw.update(gamedata.text_table(data))
        except Exception:
            continue
    rev = set()
    for ref in raw:
        text = gamedata.resolve_text(raw, *ref)
        if text:
            rev.add(text)
    _reverse_sets[key] = rev
    return rev


def build(raw):
    """table()'s (forward, reverse, templates) of one language's {(page, id): raw text}."""
    forward = {}
    reverse = defaultdict(list)
    for ref in raw:
        text = gamedata.resolve_text(raw, *ref)
        if text:
            forward[ref] = text
            reverse[text].append(ref)
    templates = defaultdict(list)
    for text, refs in reverse.items():   # a line with placeholders and words of its own ('%s' alone fits any text)
        if PLACEHOLDER.search(text) and LETTER.search(PLACEHOLDER.sub('', text)):
            templates[PLACEHOLDER.split(text)[0][:4]].append((text, refs))
    return forward, dict(reverse), dict(templates)


def has_language(game, language):
    """Whether the base game has a text file of this language."""
    return bool(_reverse_lookup(game, language))


def _glue(piece):
    return not LETTER.search(COUNT_X.sub('', piece))


def _pick(refs, target):
    """The text of these lines in the target language: the most common of their translations (ties: the first line's)."""
    found = Counter(target[r] for r in sorted(refs) if r in target)
    if not found:
        return None
    best = max(found.values())
    for r in sorted(refs):
        if r in target and found[target[r]] == best:
            return target[r]
    return None


class Translator:
    """Texts of the source language into the target language, by the game's own lines (see the module's text)."""

    def __init__(self, source, target):
        self.forward_target = target[0]
        self.reverse = source[1]
        self.templates = source[2]
        self.memo = {}

    def whole(self, text):
        refs = self.reverse.get(text)
        return _pick(refs, self.forward_target) if refs else None

    def template(self, text, depth):
        best = None
        candidates = [c for i in range(5) for c in self.templates.get(text[:i], ())]   # keyed by up to 4 leading characters
        for candidate, refs in candidates:
            parts = PLACEHOLDER.split(candidate)
            pattern = '(.+?)'.join(re.escape(p) for p in parts)
            m = re.fullmatch(pattern, text, re.S)
            if not m or (best and len(candidate) <= len(best[0])):
                continue
            out = _pick(refs, self.forward_target)
            if not out:
                continue
            marks = PLACEHOLDER.findall(candidate)
            args = [self.translate(a, depth + 1) or a for a in m.groups()]
            numbered = {mark: arg for mark, arg in zip(marks, args) if mark[1:].isdigit()}
            if numbered:
                if len(numbered) != len(marks):
                    continue
                done = re.sub(r'%\d', lambda x: numbered.get(x.group(0), x.group(0)), out)
            else:
                if len(PLACEHOLDER.findall(out)) != len(marks):
                    continue
                queue = list(args)
                done = PLACEHOLDER.sub(lambda x: queue.pop(0), out)
            best = (candidate, done)
        return best[1] if best else None

    def pieces(self, text, depth):
        """Wholly the game's lines joined by glue (numbers, punctuation, spaces): its translation, or None."""
        n = len(text)
        if n > MAX_DP:
            return None
        cuts = [i for i in range(n + 1) if i in (0, n) or not text[i - 1].isalpha() or not text[i].isalpha()]
        best = {0: (0, '')}
        for b in cuts[1:]:
            for a in cuts:
                if a >= b:
                    break
                if a not in best:
                    continue
                piece = text[a:b]
                if _glue(piece):
                    cost, out = best[a][0], best[a][1] + piece
                else:
                    core = piece.strip()
                    tr = self.whole(core) if core else None
                    if tr is None:
                        continue
                    lead = piece[:len(piece) - len(piece.lstrip())]
                    tail = piece[len(piece.rstrip()):]
                    cost, out = best[a][0] + 1, best[a][1] + lead + tr + tail
                if b not in best or cost < best[b][0]:
                    best[b] = (cost, out)
        return best[n][1] if n in best and best[n][0] > 0 else None

    def translate(self, text, depth=0):
        """The text in the target language, or None when it is not wholly the game's own lines."""
        if depth > 3 or not LETTER.search(text):
            return None
        if text in self.memo:
            return self.memo[text]
        out = self.whole(text.strip())
        if out is not None:
            out = text[:len(text) - len(text.lstrip())] + out + text[len(text.rstrip()):]
        elif '\n' in text:
            lines = text.split('\n')
            done = [self.translate(line, depth + 1) if LETTER.search(line) else line for line in lines]
            out = '\n'.join(d if d is not None else line for d, line in zip(done, lines)) \
                if any(d is not None for d, line in zip(done, lines) if LETTER.search(line)) else None
        else:
            out = self.template(text, depth) or self.pieces(text, depth)
        self.memo[text] = out
        return out


def _decode(value):
    return html.unescape(value.decode('utf-8', 'replace')).replace(NEWLINE_SAVED, '\n')


def _encode(text):
    return html.escape(text, quote=True).replace('&#x27;', "'").replace('\n', NEWLINE_SAVED).encode('utf-8')


def _wanted(m):
    return m.group(1) != b'entry' or b' title="' in m.group(0)


def texts(data):
    """[decoded text] of the save's resolved texts (the attributes TAGS / ATTRS name)."""
    out = []
    for m in TAGS.finditer(data):
        if not _wanted(m):
            continue
        for a in ATTRS.finditer(m.group(0)):
            if a.group(1) not in WHICH[m.group(1)]:
                continue
            text = _decode(a.group(2))
            if LETTER.search(text):
                out.append(text)
    return out


def source_language(game, found, own):
    """The language whose lines make most of these texts whole ((language, count)); own when no other makes more."""
    sample = list(dict.fromkeys(found))[:400]

    def score(language):
        reverse = _reverse_lookup(game, language)
        return sum(1 for t in sample if t.strip() in reverse)

    best = (own, score(own) if own is not None and has_language(game, own) else -1)
    # Early-exit BEFORE unpacking foreign language catalogs when `own` already dominates:
    # either strict majority (>50%) or a large distinct exact-catalog match (>=24 texts and >=33%).
    if best[1] * 2 > len(sample) or (best[1] >= STRONG_MATCH_MIN and best[1] * 3 >= len(sample)):
        return best
    for language in dict.fromkeys([44, *KNOWN]):
        if language == own or not has_language(game, language):
            continue
        s = score(language)
        if s > best[1]:
            best = (language, s)
        if best[1] * 2 > len(sample):
            break
    return best


def localize_bytes(data, game, own, source=None):
    """(new bytes, {'source', 'texts', 'changed'}) of a save's uncompressed XML with its resolved texts in language own."""
    found = texts(data)
    if source is None:
        source, _count = source_language(game, found, own)
    note = {'source': source, 'own': own, 'texts': len(found), 'changed': 0}
    if not found or source is None or source == own or not has_language(game, own):
        return data, note
    tr = Translator(table(game, source), table(game, own))

    def attr(m, which):
        if m.group(1) not in which:
            return m.group(0)
        text = _decode(m.group(2))
        out = tr.translate(text) if LETTER.search(text) else None
        if out is None or out == text:
            return m.group(0)
        note['changed'] += 1
        return m.group(1) + b'="' + _encode(out) + b'"'

    def tag(m):
        if not _wanted(m):
            return m.group(0)
        which = WHICH[m.group(1)]
        return ATTRS.sub(lambda a: attr(a, which), m.group(0))

    return TAGS.sub(tag, data), note


def copy(snapshot, dest, game=None, language=None, log=None):
    """Copy a session save to dest with its resolved texts in this PC's language (language: X4's id; None: the view's
    lang.dat). A plain copy when it is off, the language is unknown, the save is not a gzip XML save or anything fails (the
    texts are presentation only). Returns the note ({'source', 'own', 'texts', 'changed'} or {'off': why})."""
    snapshot, dest = Path(snapshot), Path(dest)
    if language is None and game is not None:
        language = own_language(game)
    why = None if enabled() else 'off'
    why = why or (None if game is not None and language is not None else 'no language')
    why = why or (None if snapshot.name.lower().endswith('.xml.gz') else 'not a gzip save')
    note = {'off': why}
    if why is None:
        cache_key = None
        try:
            st = snapshot.stat()
            cache_key = (os.path.realpath(snapshot), st.st_size, st.st_mtime_ns, _game_key(game), int(language))
        except OSError:
            cache_key = None
        if cache_key is not None and cache_key in _copy_cache:
            cached_note = dict(_copy_cache[cache_key])
            shutil.copyfile(snapshot, dest)
            return cached_note
        try:
            with gzip.open(snapshot, 'rb') as f:
                data = f.read()
            out, note = localize_bytes(data, game, language)
            if note['changed']:
                part = dest.with_name(dest.name + '.part')
                with gzip.open(part, 'wb', compresslevel=1) as f:
                    f.write(out)
                part.replace(dest)
                if log:
                    log(f"save texts: {note['changed']} of {note['texts']} in language {language} (the save's: {note['source']})")
                return note
            if cache_key is not None:
                if len(_copy_cache) >= _COPY_CACHE_MAX:
                    _copy_cache.clear()
                _copy_cache[cache_key] = dict(note)
        except Exception as error:   # the texts are presentation: never a reason not to load
            note = {'off': f'{type(error).__name__}: {error}'}
    shutil.copyfile(snapshot, dest)
    if log and why not in (None, 'off'):
        log(f"save texts: as saved ({note['off']})")
    return note
