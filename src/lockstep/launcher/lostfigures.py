"""Steps of stories and missions that have lost their player's figure get it again behind the next load (row 608, 1 Jan 2027).

A step that waits for its player to come near a thing, to reach a sector or to leave one keeps the player's figure it began with.
A load makes players 2..N new figures, and the continue points whatever held the old one at the new one
(tools/dev/native_gate_player_refs.py). In the saves of a dedicated server it did not (milestone.taken_out), so the load made
the reference one to nobody, and X4 writes that into every later save as [0x0]: no scan can say any more whose figure it was.
Such a step waits for good. MEASURED on the public server: the Hyperion story's three gates, looked at every 2 s, by nobody.

What the save still says: the step, the library it waits in, and who owns the mission or story. So a reference to nobody is its
owner's figure when all of this holds:
- the step waits in one of the five libraries of X4's that take the player's figure by themselves (STEPS). READING of X4's scripts,
  1 Jan 2027: 154 steps in 22 scripts wait so;
- it waits still: a part of it is waiting or active. A step whose own thing was destroyed has ended, X4 sees to that;
- X4's script gives the step nobody else to watch. Another thing that is gone is never made into the player;
- one of players 2..N owns it. Player 1's figure is in every save and is never lost.
A story copy is left alone: it has a watch of its own (native_gate_plot_copies.step_watch). Everything else is only named in
player-refs.txt (why=lost fix=none). An error in here ends no Continue and no Resync.

THE LIST HAS ROOM FOR 64 DIFFERENT NAMES of variables, in every player's launcher, also in older ones. Above that the whole repair was
given up, with what it had always put right. On a dedicated server it has hundreds of references now instead of none, so the 64
names that matter most stay (within), and the log says how many were left out."""
from collections import Counter
import re

NOBODY = 0
NAME = re.compile(r'\$[A-Za-z_][A-Za-z0-9_]{0,63}')
# The library of md.LIB_Generic: the variable that holds whom it watches, player.entity unless the step names another.
STEPS = {'ApproachObject_Handler': '$ApproachObject', 'ApproachLocation_Handler': '$ApproachObject', 'ReachedSector': '$TargetObject',
         'LeftSector': '$TargetObject', 'ReachedSameSector': '$TargetObject2'}


def looked_for(objects):
    """The slots' objects for the scan, and nobody beside them."""
    return {**objects, NOBODY: (0, 'nobody')}


def apart(s, objects):
    """Take the references to nobody out of what the scan found, so that all else goes on as if it had not looked for them. Returns
    those that a script's variable holds by itself (in a list or a group nobody is an empty place, as X4 leaves it)."""
    lost = [r for r in s.md if r.obj == NOBODY and r.path == r.var]
    s.md = [r for r in s.md if r.obj != NOBODY]
    s.ai = [r for r in s.ai if r.obj != NOBODY]
    s.missions = [r for r in s.missions if r.obj != NOBODY]
    s.objects = objects
    return lost


def within(findings, taken, most):
    """(the findings with at most `most` different names to repair, how many were left out). taken: names that stand in the list
    anyway (what an earlier game still waited for). First the variables a step watches its player by, then those with a ship or
    player 1's figure, which the repair always had, then by how many references each has. What is left out is named only."""
    def name(f):
        return NAME.match(f.var).group(0) if NAME.match(f.var) else f.var
    repaired = [f for f in findings if f.fix in ('md', 'save')]
    many, always = Counter(map(name, repaired)), {name(f) for f in repaired if f.fix == 'save'}
    first = [n for n in dict.fromkeys(map(name, repaired)) if n not in taken]
    first.sort(key=lambda n: (n not in STEPS.values(), n not in always, -many[n]))
    kept = {*taken, *first[:max(0, most - len(taken))]}
    out = [f if f.fix not in ('md', 'save') or name(f) in kept else f._replace(fix='none') for f in findings]
    return out, sum(1 for a, b in zip(findings, out) if a.fix != b.fix)


def waits(s, cue):
    """A part of the step is waiting or active still."""
    todo, seen = [cue], set()
    while todo:
        for child in s.children.get(todo.pop(), ()):
            if child not in seen:
                if s.state_of.get(child) in ('waiting', 'active'):
                    return True
                seen.add(child)
                todo.append(child)
    return False


def is_the_players(xml, name, library, var):
    """X4's script (xml: parsed, or None) has the step `name` wait in `library` for the player's own figure: it gives the library
    nobody else. False as well where the script is not known or has no such step."""
    steps = [c for c in xml.iter('cue') if c.get('name') == name and (c.get('ref') or '').split('.')[-1] == library] if xml is not None else []
    given = [p.get('value') or '' for c in steps for p in c.findall('param') if p.get('name') == var[1:]]
    return bool(steps) and all(value.strip() == 'player.entity' for value in given)


def heal(s, lost, refs, scripts, definition):
    """The findings (native_gate_player_refs.Finding) for the references to nobody in `lost` (apart): the session's own script puts
    the owner's new figure there as it does for one that this load takes out, and has the step's listeners made anew."""
    table, out = refs.owner_table(s), []
    for r in lost:
        library = s.names.get(refs.library_of(s, r.cue))
        script = s.script_of.get(r.cue) or ''
        if STEPS.get(library) != r.var or refs.OURS.search(script) or refs.OWNED_SCRIPT.search(script) or not waits(s, r.cue):
            continue
        slot, how = refs.owner(s, r.cue, table, scripts)
        if slot == 1:
            continue
        mends = bool(slot) and is_the_players(definition(script), refs.static_name(s, r.cue), library, r.var)
        out.append(refs.Finding('lost', 'md' if mends else 'none', 'md', slot, how, slot, 'player', NOBODY, r.cue, refs.cue_path(s, r.cue),
                                r.path, r.line, slot))
    return out
