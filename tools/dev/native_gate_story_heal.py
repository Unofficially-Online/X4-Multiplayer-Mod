"""A story that stands still because one talk in it was never spoken goes on behind the next load (31 Dec 2026).

In 0.29.8 the module dead_objects hid a story's dead actor from X4's scripts. In 'Wartime Economics' (Story_Yaki, chapter 8)
the script ends the wingmate's ship with the wingmate aboard and has them speak 7 s later: that speech failed, the step
behind it waits for its end for good, and leaving and coming back keeps it so. The cure is in the module; a world that
stands there already needs its talk once more.

The continue (src/lockstep/launcher/milestone.py player_refs: every Continue and every Resync) looks for such a place in
each story script of the save, X4's own and every slot's copy, and sets the ONE speaking step from complete to active
again in the copy that everybody loads, so it is the same on every PC. X4 saves a step that waits out its delay just so,
and runs it behind the load when its time has come (0x1115960). The load itself brings the actor back: a save does not
say that somebody is dead.

Only when all of it is true: the speaking step is complete, the step that waits for the end of its speech and the one the
talk leads to both still wait, and the actor is in the story's own list of actors as a whole person (not aboard
something). A save made in the few seconds while the actor speaks looks the same: the talk then begins again.
The talk comes LEAD seconds behind the save, and not at once: what follows it (an attack) should find its player in the
game, and who of them comes is decided at Start, after this copy was made. A time that was set by a continue before this one
is never shortened; only when it has all but come it is LEAST seconds again, for everybody has to load first.
With the fast way of joining (off since 28 Dec) the places nobody sits in are known here (`away`): then the story stays as
it is until they are back, and a talk that was set for them and has not come yet is taken back.

One row in the continue's log for each place found:
    STORY_HEAL slot= script= cue= actor= was=<state>@<time> now=<state>@<time> result=speaks_again|waits_for_player|no_actor|no_time
"""
from collections import namedtuple
import gzip
import re

# script: X4's name; speaks: the step whose speech failed, delay: its own, in seconds; waits: the step that waits for the end
# of that speech; leads_to: where the talk leads; actor: the variable that holds who speaks
Scene = namedtuple('Scene', 'script speaks delay waits leads_to actor')
SCENES = (Scene('Story_Yaki', 'Ch8_3_Dialog_1', 7.0, 'Ch8_3_Dialog_2_Visual', 'Ch8_4_Flee', '$WingmateActor'),)
# The actor speaks so many seconds of game time behind the save: LEAD the first time, for a player who is not in the game (a
# parked one) is not known when the save is made; LEAST is what a load of everybody together needs.
LEAD, LEAST = 480.0, 60.0
SCRIPT = re.compile(r'(%s)(?:_T\d+)?(?:_P\d+)?' % '|'.join(sorted({scene.script for scene in SCENES})))
SCRIPT_LINES = re.compile(rb'\n[ \t]*<script [^\n]*name="%s"' % SCRIPT.pattern.encode())
GAME_TIME = re.compile(rb'<game [^>]*\btime="(\d+(?:\.\d+)?)"')
STATE = re.compile(rb' state="(\w+)"(?: time="(\d+(?:\.\d+)?)")?')
HEAD = 1 << 16   # the save's own time is in its first lines

Cue = namedtuple('Cue', 'id line state time text')


def saved_at(save):
    """The save's game time in seconds, or None."""
    with (gzip.open if str(save).endswith('.gz') else open)(save, 'rb') as source:
        m = GAME_TIME.search(source.read(HEAD))
    return float(m.group(1)) if m else None


def scripts_of(s, save, refs):
    """(name, its lines [(number, line)]) of each script a scene is in. From the text the scan kept (s.md_text); the
    scan that read line by line kept none: then the save is read for them."""
    if s.md_text is not None:
        from native_gate_refs_fast import lines_of
        text, before = s.md_text
        for m in SCRIPT_LINES.finditer(text):
            head = refs.SCRIPT_LINE.match(text[m.start() + 1:text.find(b'\n', m.end())])
            end = text.find(b'\n</script>', m.start())
            if head and not head.group(2) and end >= 0:
                lines = lines_of(text[m.start():end + 1], before + text.count(b'\n', 0, m.start()), lambda: None)
                yield head.group(1).decode(), list(lines)
        return
    name, lines = None, []
    for n, line in refs.numbered_lines(save, lambda: SCRIPT_LINES if name is None else None):
        if name is None:
            head = refs.SCRIPT_LINE.match(line)
            name, lines = (head.group(1).decode(), [(n, line)]) if head and not head.group(2) else (None, [])
        elif line.strip().startswith(b'</script>'):
            yield name, lines
            name = None
        else:
            lines.append((n, line))


def read(lines, refs):
    """({name: Cue}, {variable: saved number}, the saved numbers of the actors that are whole in the script's own list)."""
    cues, variables, whole, last = {}, {}, set(), b''
    for n, line in lines:
        text = line.strip()
        if text.startswith(b'<cue '):
            m = refs.CUE.match(text)
            a = refs._attrs(m.group(2)) if m else {}
            if a.get('name'):
                cues.setdefault(a['name'], Cue(m.group(1).decode(), n, a.get('state'), a.get('time'), text))
        elif text.startswith(b'<value ') and b'type="component"' in text:
            a = refs._attrs(text)
            variables.setdefault(a.get('name'), refs._obj(a.get('value') or ''))
        elif last == b'<actor>' and text.startswith(b'<component '):
            whole.add(refs._obj(refs._attrs(text).get('id') or ''))
        last = text
    return cues, variables, whole


def heal(s, save, refs, scripts=None, away=()):
    """(edits, rows): the copy's edits that have a talk spoken again (native_gate_player_refs.rewrite), and the log's rows.
    s: the scan of `save`; refs: the module native_gate_player_refs; scripts: {script: slot}; away: the slots that are
    open at the start (the fast way of joining alone names any)."""
    edits, rows, now, table = {}, [], saved_at(save), None
    for name, lines in scripts_of(s, save, refs):
        cues, variables, whole = read(lines, refs)
        for scene in SCENES:
            if SCRIPT.fullmatch(name).group(1) != scene.script:
                continue
            talk, waits, leads_to = (cues.get(cue) for cue in (scene.speaks, scene.waits, scene.leads_to))
            if not (talk and waits and leads_to and talk.time) or (waits.state, leads_to.state) != ('waiting', 'waiting'):
                continue
            was = STATE.search(talk.text)
            # active with a time that is still to come: set so by the continue before this one, and not spoken yet
            is_set = talk.state == 'active' and now is not None and float(talk.time) > now
            # (the copy changes a part of a line that stands there once, and ends with an error otherwise)
            if was is None or talk.text.count(was.group(0)) != 1 or not (talk.state == 'complete' or is_set):
                continue
            table = refs.owner_table(s) if table is None else table
            slot = refs.owner(s, talk.id, table, scripts or {})[0] or 1
            actor = variables.get(scene.actor)
            state, at, result = talk.state, talk.time, 'speaks_again'
            if now is None:
                result = 'no_time'
            elif not actor or actor not in whole:
                result = 'no_actor'
            elif slot in away:
                result = 'waits_for_player'
                state, at = ('complete', now) if is_set else (state, at)
            elif not is_set or float(talk.time) < now + LEAST - scene.delay:
                state, at = 'active', now + (LEAST if is_set else LEAD) - scene.delay
            at = at if isinstance(at, str) else f'{at:.3f}'.rstrip('0').rstrip('.')
            if (state, at) != (talk.state, talk.time):
                edits[talk.line] = ('swap', was.group(0), f' state="{state}" time="{at}"'.encode())
            rows.append(f'STORY_HEAL slot={slot} script={name} cue={scene.speaks} actor={"0x%x" % actor if actor else "-"} '
                        f'was={talk.state}@{talk.time} now={state}@{at} result={result}')
    return edits, rows
