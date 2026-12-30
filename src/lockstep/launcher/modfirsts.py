"""The first settings of a game's mods, for every player (md/x4lan_mod_firsts.xml, made at the session's start on each PC).

A mod may keep its settings on the player's person: a script that hears the start of a game, or a load, writes them there
if they are not there yet (<do_if value="not player.entity.$speed?"><set_value name="player.entity.$speed" .../>). X4 has
one player, so that is player 1's person; the others' persons are made later, and no start is heard for them. What the mod
then looks up in their names is missing for the whole game, behind a Resync too: that one gives back only what a person had
(native_gate_player_refs.py, PLAYER_MEMORY). MEASURED 30 Dec 2026: a map tool's marks for player 2, 'Property lookup failed'.

So once a player's person has stood in the world for GIVE_AFTER (what a Resync gives back is there by then), each such name
it lacks is copied from player 1's person, once, by one script at the same step on every PC. A name it has stays. Copied
are numbers, words, and lists and tables of only those (the copy is that player's own); anything else (a ship, a station)
is player 1's and stays with him. One row each, with the values he has then: MOD_FIRSTS.

Nothing here knows a mod's name. The names are read from the scripts of the game's active mods (modscripts.scripts), the
same on every PC of a game (same mods, same files): written by a cue that hears a start (starts), under 'not there yet'
(FIRST) for a name of the person. One that starts as an empty list or table is a mod's work list, which it makes itself.
A game without such a mod gets no script.
"""
import re
from pathlib import Path
from xml.etree import ElementTree

from . import modscripts

FILE = 'md/x4lan_mod_firsts.xml'
SCRIPT = 'X4LAN_ModFirsts'
MAX_SLOTS = 8
GIVE_AFTER = '5s'
NAMES_MAX = 512
SHOWN_MAX = 40                            # names, and entries of one table, whose values stand in the row
MARK = '$X4LAN_Firsts'                    # on a person: its turn has come (no mod's name, and no Resync gives it back)
PERSON = r'@?player\.entity\.(\$[A-Za-z_][A-Za-z0-9_]{0,63})'
NAME = re.compile(PERSON)
FIRST = re.compile(rf'not\s+{PERSON}\?|{PERSON}\s*==\s*null\b|{PERSON}\s+lt\s')
EMPTY = re.compile(r'(?:table)?\[\s*\]')
STARTS = {'event_game_loaded', 'event_game_started', 'event_universe_generated'}
SETUP = re.compile(r'md\.setup\.', re.I)  # X4's own script that says a new game is there
OURS = re.compile(r'(?i)\$x4lan|\$__MOD_USERDATA$')   # ours, and the API's options (modoptions: one table for everybody)


def _cues(texts):
    """{(script, cue), lower case: its element} of the scripts in TEXTS ({path: bytes})."""
    out = {}
    for name in sorted(texts):
        try:
            root = ElementTree.fromstring(texts[name])
        except (ElementTree.ParseError, ValueError):
            continue
        if root.tag == 'mdscript' and root.get('name'):
            for cue in root.iter('cue'):
                if cue.get('name'):
                    out[root.get('name').lower(), cue.get('name').lower()] = cue
    return out


def _key(script, ref):
    """The (script, cue) a reference in SCRIPT names: 'md.Other.Cue', 'Cue', 'this.Cue'."""
    parts = (ref or '').strip().lower().split('.')
    return (parts[1], parts[2]) if parts[0] == 'md' and len(parts) > 2 else (script, parts[-1])


def _part(cue, tag):
    found = cue.find(tag)
    return [] if found is None else list(found.iter())


def starts(cues):
    """The cues that hear a start: of the game or a load, or of the mod's Lua ('reloaded'); and what those signal."""
    out = {key for key, cue in cues.items() for e in _part(cue, 'conditions')
           if e.tag in STARTS or e.tag == 'event_cue_signalled' and SETUP.match(e.get('cue') or '')
           or e.tag == 'event_ui_triggered' and 'reloaded' in (e.get('control') or '').lower()}
    before = -1
    while len(out) != before:
        before = len(out)
        for key, cue in cues.items():
            if any(e.tag == 'event_cue_signalled' and e.get('cue') and _key(key[0], e.get('cue')) in out
                   for e in _part(cue, 'conditions')):
                out.add(key)
            if key in out:
                out.update(set(cues) & {_key(key[0], e.get('cue')) for e in _part(cue, 'actions')
                                        if e.tag in ('signal_cue', 'signal_cue_instantly')})
    return out


def _written(element, first, out):
    for e in element:
        now = first or e.tag in ('do_if', 'do_elseif') and bool(FIRST.search(e.get('value') or ''))
        name = NAME.fullmatch((e.get('name') or '').strip()) if e.tag == 'set_value' and now else None
        if name and not EMPTY.fullmatch((e.get('exact') or '').strip()) and not OURS.match(name[1]):
            out.add(name[1])
        _written(e, now, out)


def names(environ=None):
    """The names of all active mods' first settings, sorted, each once."""
    texts = {}
    for n, one in enumerate(modscripts.scripts(environ)):
        texts.update({f'{n:04} {path}': data for path, data in one.items()})
    cues, out = _cues(texts), set()
    for key in starts(cues):
        for actions in cues[key].findall('actions'):
            _written(actions, False, out)
    return sorted(out)[:NAMES_MAX]


PLAIN = '((typeof {0}).isnumeric or (typeof {0}).isstring)'


def text(found):
    """The script that gives the names FOUND; '' for none."""
    if not found:
        return ''
    root = ElementTree.Element('mdscript', {'name': SCRIPT, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
                                            'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    cues = ElementTree.SubElement(root, 'cues')

    def put(parent, tag, **attrs):
        return ElementTree.SubElement(parent, tag, attrs)

    def whole(parent, kind, each, parts):   # a list or table of numbers and words only: a copy of it
        held = put(parent, 'do_elseif', value=f'typeof $v == datatype.{kind}')
        put(held, 'set_value', name='$plain', exact='true')
        loop = put(held, 'do_for_each', name='$one', **{'in': each})
        for part in parts:
            put(put(loop, 'do_if', value='not ' + PLAIN.format(part)), 'set_value', name='$plain', exact='false')
        put(put(held, 'do_if', value='$plain'), 'set_value', name='$v', exact='$v.clone')

    for k in range(2, MAX_SLOTS + 1):
        at = f'global.$X4LAN_Players.{{{k}}}'
        cue = put(cues, 'cue', name=f'Person_{k}', namespace='this', instantiate='true', checkinterval='1s')
        put(put(cue, 'conditions'), 'check_value', value=f'global.$X4LAN_Players? and @{at}.exists and not {at}.{MARK}?')
        a = put(cue, 'actions')
        put(a, 'set_value', name='$p', exact=at)
        put(a, 'set_value', name=f'$p.{MARK}', exact='1')
        give = put(put(cue, 'cues'), 'cue', name=f'Give_{k}')
        put(give, 'delay', exact=GIVE_AFTER)
        a = put(give, 'actions')
        put(a, 'set_value', name='$from', exact='@global.$X4LAN_Players.{1}')
        both = put(a, 'do_if', value='@$p.exists and @$from.exists')   # a person of before a Resync gets nothing: the next one does
        put(both, 'set_value', name='$names', exact='[' + ', '.join(f"'{name}'" for name in found) + ']')
        for counter in ('$given', '$had', '$none'):
            put(both, 'set_value', name=counter, exact='0')
        for words in ('$left', '$values'):
            put(both, 'set_value', name=words, exact="''")
        each = put(both, 'do_for_each', name='$name', counter='$n', **{'in': '$names'})
        put(put(each, 'do_if', value='$p.{$name}?'), 'set_value', name='$had', operation='add')
        put(put(each, 'do_elseif', value='not $from.{$name}?'), 'set_value', name='$none', operation='add')
        new = put(each, 'do_else')
        put(new, 'set_value', name='$v', exact='$from.{$name}')
        put(put(new, 'do_if', value=PLAIN.format('$v')), 'set_value', name='$plain', exact='true')
        whole(new, 'table', '$v.keys.list', ('$one', '$v.{$one}'))
        whole(new, 'list', '$v', ('$one',))
        put(put(new, 'do_else'), 'set_value', name='$plain', exact='false')
        gives = put(new, 'do_if', value='$plain')
        put(gives, 'set_value', name='$p.{$name}', exact='$v')
        put(gives, 'set_value', name='$given', operation='add')
        put(put(new, 'do_else'), 'set_value', name='$left', exact="$left + ' ' + $name")
        shown = put(each, 'do_if', value=f'$n le {SHOWN_MAX} and $p.{{$name}}?')
        put(shown, 'set_value', name='$v', exact='$p.{$name}')
        for tag, kind, held, value in (('do_if', 'table', '$v.keys.list', "'.' + $one + '=' + $v.{$one}"), ('do_elseif', 'list', '$v', "'.' + $m + '=' + $one")):
            entry = put(put(shown, tag, value=f'typeof $v == datatype.{kind}'), 'do_for_each', name='$one', counter='$m', **{'in': held})
            put(put(entry, 'do_if', value=f'$m le {SHOWN_MAX}'), 'set_value', name='$values', exact=f"$values + ' ' + $name + {value}")
        put(put(shown, 'do_else'), 'set_value', name='$values', exact="$values + ' ' + $name + '=' + $v")
        put(both, 'debug_text', text=f"'[X4LAN] MOD_FIRSTS slot={k} of=%s given=%s had=%s none=%s left=%s time=%s values=%s'"
                                     ".[$names.count, $given, $had, $none, (if $left == '' then '-' else $left), player.age, $values]")
    ElementTree.indent(root, ' ')
    return ('<?xml version="1.0" encoding="utf-8"?>\n<!-- Generated by src/lockstep/launcher/modfirsts.py for one session. -->\n'
            + ElementTree.tostring(root, encoding='unicode') + '\n')


def write(target, environ=None):
    """The script of the game's active mods into the extension TARGET, an earlier one out; the files written."""
    path, script = Path(target) / FILE, text(names(environ))
    if not script:
        path.unlink(missing_ok=True)
        return []
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(script, encoding='utf-8')
    return [FILE]
